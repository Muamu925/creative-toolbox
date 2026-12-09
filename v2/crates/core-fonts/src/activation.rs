use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ActivationError {
    #[error("字体文件不存在或无法读取：{0}")]
    MissingFile(String),
    #[error("平台临时激活失败：{0}")]
    PlatformFailed(String),
}

#[derive(Debug)]
struct ActiveHandle {
    path: PathBuf,
}

impl Drop for ActiveHandle {
    fn drop(&mut self) {
        let _ = platform_unregister(&self.path);
    }
}

/// Manages process-scoped temporary font activation handles.
/// Every activated handle is revoked on explicit deactivation or when dropped.
#[derive(Debug, Default)]
pub struct TempActivationManager {
    active: BTreeMap<String, ActiveHandle>,
}

impl TempActivationManager {
    pub fn is_active(&self, font_id: &str) -> bool {
        self.active.contains_key(font_id)
    }

    pub fn active_ids(&self) -> Vec<String> {
        self.active.keys().cloned().collect()
    }

    pub fn activate(&mut self, font_id: &str, path: &Path) -> Result<(), ActivationError> {
        if self.active.contains_key(font_id) {
            return Ok(());
        }
        if !path.is_file() {
            return Err(ActivationError::MissingFile(path.display().to_string()));
        }
        platform_register(path)?;
        self.active.insert(
            font_id.to_string(),
            ActiveHandle {
                path: path.to_path_buf(),
            },
        );
        Ok(())
    }

    pub fn deactivate(&mut self, font_id: &str) -> bool {
        self.active.remove(font_id).is_some()
    }
}

#[cfg(target_os = "macos")]
mod macos_ffi {
    use super::ActivationError;
    use std::ffi::c_void;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    const K_CT_FONT_MANAGER_SCOPE_PROCESS: u32 = 1;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: *const c_void,
            buffer: *const u8,
            buf_len: isize,
            is_directory: bool,
        ) -> *const c_void;
        fn CFRelease(cf: *const c_void);
    }

    #[link(name = "CoreText", kind = "framework")]
    extern "C" {
        fn CTFontManagerRegisterFontsForURL(
            font_url: *const c_void,
            scope: u32,
            error: *mut *const c_void,
        ) -> bool;
        fn CTFontManagerUnregisterFontsForURL(
            font_url: *const c_void,
            scope: u32,
            error: *mut *const c_void,
        ) -> bool;
    }

    pub fn register(path: &Path) -> Result<(), ActivationError> {
        let bytes = path.as_os_str().as_bytes();
        // SAFETY: bytes is a valid UTF-8/OS path slice for CFURLCreateFromFileSystemRepresentation.
        let url = unsafe {
            CFURLCreateFromFileSystemRepresentation(
                std::ptr::null(),
                bytes.as_ptr(),
                bytes.len() as isize,
                false,
            )
        };
        if url.is_null() {
            return Err(ActivationError::PlatformFailed(
                "无法构造字体路径 CFURL".to_string(),
            ));
        }

        let mut cf_err: *const c_void = std::ptr::null();
        let ok = unsafe {
            CTFontManagerRegisterFontsForURL(url, K_CT_FONT_MANAGER_SCOPE_PROCESS, &mut cf_err)
        };
        unsafe {
            CFRelease(url);
            if !cf_err.is_null() {
                CFRelease(cf_err);
            }
        }
        if ok {
            Ok(())
        } else {
            Err(ActivationError::PlatformFailed(
                "CoreText 拒绝注册该字体文件（可能格式损坏或已重复注册）".to_string(),
            ))
        }
    }

    pub fn unregister(path: &Path) -> Result<(), ActivationError> {
        let bytes = path.as_os_str().as_bytes();
        let url = unsafe {
            CFURLCreateFromFileSystemRepresentation(
                std::ptr::null(),
                bytes.as_ptr(),
                bytes.len() as isize,
                false,
            )
        };
        if url.is_null() {
            return Ok(());
        }
        let mut cf_err: *const c_void = std::ptr::null();
        let _ = unsafe {
            CTFontManagerUnregisterFontsForURL(url, K_CT_FONT_MANAGER_SCOPE_PROCESS, &mut cf_err)
        };
        unsafe {
            CFRelease(url);
            if !cf_err.is_null() {
                CFRelease(cf_err);
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
mod windows_ffi {
    use super::ActivationError;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    const SESSION_FONT: u32 = 0;
    const WM_FONTCHANGE: u32 = 0x001D;
    const HWND_BROADCAST: usize = 0xFFFF;

    #[link(name = "gdi32")]
    extern "system" {
        fn AddFontResourceExW(name: *const u16, fl: u32, res: *mut c_void) -> i32;
        fn RemoveFontResourceExW(name: *const u16, fl: u32, pdv: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn SendNotifyMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
    }

    fn notify_font_change() {
        unsafe { SendNotifyMessageW(HWND_BROADCAST as *mut c_void, WM_FONTCHANGE, 0, 0) };
    }

    pub fn register(path: &Path) -> Result<(), ActivationError> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let added =
            unsafe { AddFontResourceExW(wide.as_ptr(), SESSION_FONT, std::ptr::null_mut()) };
        if added > 0 {
            notify_font_change();
            Ok(())
        } else {
            Err(ActivationError::PlatformFailed(
                "Windows GDI AddFontResourceExW 注册失败".to_string(),
            ))
        }
    }

    pub fn unregister(path: &Path) -> Result<(), ActivationError> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let removed =
            unsafe { RemoveFontResourceExW(wide.as_ptr(), SESSION_FONT, std::ptr::null_mut()) };
        if removed != 0 {
            notify_font_change();
        }
        Ok(())
    }
}

fn platform_register(path: &Path) -> Result<(), ActivationError> {
    #[cfg(target_os = "macos")]
    {
        macos_ffi::register(path)
    }
    #[cfg(target_os = "windows")]
    {
        windows_ffi::register(path)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
        Ok(())
    }
}

fn platform_unregister(path: &Path) -> Result<(), ActivationError> {
    #[cfg(target_os = "macos")]
    {
        macos_ffi::unregister(path)
    }
    #[cfg(target_os = "windows")]
    {
        windows_ffi::unregister(path)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rejects_missing_font_file() {
        let dir = tempdir().unwrap();
        let mut mgr = TempActivationManager::default();
        let err = mgr
            .activate("f1", &dir.path().join("nope.ttf"))
            .unwrap_err();
        assert!(matches!(err, ActivationError::MissingFile(_)));
        assert!(!mgr.is_active("f1"));
    }
}
