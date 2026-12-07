use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const SHORTCUT_DISPLAY_NAME: &str = "创作工具箱 v2";
pub const SHORTCUT_DESCRIPTION: &str = "创作工具箱 v2 · 设计师与创作者桌面效率工作台";

#[derive(Debug, Error)]
pub enum ShortcutError {
    #[error("当前系统暂不支持自动管理桌面快捷方式：{0}")]
    UnsupportedPlatform(String),
    #[error("{0}")]
    TargetUnavailable(String),
    #[error("{0}")]
    Conflict(String),
    #[error("执行系统快捷方式命令失败：{0}")]
    CommandFailed(String),
    #[error("读写快捷方式失败：{0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopShortcutStatus {
    pub supported: bool,
    pub exists: bool,
    pub shortcut_path: Option<String>,
    pub target_path: Option<String>,
    pub platform: String,
    pub note: Option<String>,
}

/// Walk up from an executable path inside a macOS `.app` bundle to find the bundle root.
/// Example: `/Applications/创作工具箱 v2.app/Contents/MacOS/desktop` -> `/Applications/创作工具箱 v2.app`.
pub fn resolve_macos_app_bundle(exe_path: &Path) -> Option<PathBuf> {
    for ancestor in exe_path.ancestors() {
        if let Some(ext) = ancestor.extension() {
            if ext.eq_ignore_ascii_case("app") {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    None
}

/// Build the canonical shortcut file path inside a resolved desktop directory.
pub fn build_shortcut_path(desktop_dir: &Path, is_windows: bool) -> PathBuf {
    if is_windows {
        desktop_dir.join(format!("{SHORTCUT_DISPLAY_NAME}.lnk"))
    } else {
        desktop_dir.join(format!("{SHORTCUT_DISPLAY_NAME}.app"))
    }
}

#[cfg(target_os = "windows")]
fn resolve_windows_desktop_dir() -> Result<PathBuf, ShortcutError> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if let Ok(output) = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; [Environment]::GetFolderPath('Desktop')",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if output.status.success() {
            let dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !dir.is_empty() {
                return Ok(PathBuf::from(dir));
            }
        }
    }

    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let fallback = PathBuf::from(profile).join("Desktop");
        if fallback.is_dir() {
            return Ok(fallback);
        }
    }

    Err(ShortcutError::TargetUnavailable(
        "未能定位当前用户的 Windows 桌面目录".to_string(),
    ))
}

#[cfg(target_os = "macos")]
fn resolve_macos_desktop_dir() -> Result<PathBuf, ShortcutError> {
    let home = std::env::var_os("HOME").ok_or_else(|| {
        ShortcutError::TargetUnavailable("未能定位当前用户的桌面目录（缺少 HOME）".to_string())
    })?;
    Ok(PathBuf::from(home).join("Desktop"))
}

#[cfg(target_os = "macos")]
fn resolve_macos_target_bundle() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bundle) = resolve_macos_app_bundle(&exe) {
            return Some(bundle);
        }
    }
    let installed = PathBuf::from("/Applications").join(format!("{SHORTCUT_DISPLAY_NAME}.app"));
    if installed.exists() {
        return Some(installed);
    }
    None
}

pub fn get_desktop_shortcut_status() -> DesktopShortcutStatus {
    #[cfg(target_os = "windows")]
    {
        let target_path = std::env::current_exe()
            .ok()
            .map(|p| p.display().to_string());
        match resolve_windows_desktop_dir() {
            Ok(desktop_dir) => {
                let link_path = build_shortcut_path(&desktop_dir, true);
                let exists = link_path.exists();
                DesktopShortcutStatus {
                    supported: true,
                    exists,
                    shortcut_path: Some(link_path.display().to_string()),
                    target_path,
                    platform: "windows".to_string(),
                    note: if exists {
                        Some("桌面快捷方式已就绪，双击即可启动创作工具箱 v2".to_string())
                    } else {
                        Some(
                            "支持自动识别 OneDrive 或自定义桌面路径并生成 .lnk 快捷方式"
                                .to_string(),
                        )
                    },
                }
            }
            Err(err) => DesktopShortcutStatus {
                supported: false,
                exists: false,
                shortcut_path: None,
                target_path,
                platform: "windows".to_string(),
                note: Some(err.to_string()),
            },
        }
    }

    #[cfg(target_os = "macos")]
    {
        let target = resolve_macos_target_bundle();
        let target_path = target.as_ref().map(|p| p.display().to_string());
        match resolve_macos_desktop_dir() {
            Ok(desktop_dir) => {
                let link_path = build_shortcut_path(&desktop_dir, false);
                let exists = std::fs::symlink_metadata(&link_path).is_ok();
                let note = if exists {
                    Some("桌面快捷方式已就绪，双击即可打开创作工具箱 v2".to_string())
                } else if target.is_none() {
                    Some(
                        "当前为开发模式运行，安装至「应用程序」后即可一键创建桌面快捷方式"
                            .to_string(),
                    )
                } else {
                    Some("将在桌面创建指向应用本体的轻量替身（不复制应用体积）".to_string())
                };
                DesktopShortcutStatus {
                    supported: target.is_some() || exists,
                    exists,
                    shortcut_path: Some(link_path.display().to_string()),
                    target_path,
                    platform: "macos".to_string(),
                    note,
                }
            }
            Err(err) => DesktopShortcutStatus {
                supported: false,
                exists: false,
                shortcut_path: None,
                target_path,
                platform: "macos".to_string(),
                note: Some(err.to_string()),
            },
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        DesktopShortcutStatus {
            supported: false,
            exists: false,
            shortcut_path: None,
            target_path: None,
            platform: std::env::consts::OS.to_string(),
            note: Some("当前操作系统暂不支持一键创建桌面快捷方式".to_string()),
        }
    }
}

pub fn create_desktop_shortcut() -> Result<DesktopShortcutStatus, ShortcutError> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const PS_CREATE_SHORTCUT: &str = r#"
$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject WScript.Shell
$sc = $shell.CreateShortcut($env:CT_SHORTCUT_LINK)
$sc.TargetPath = $env:CT_SHORTCUT_TARGET
$sc.WorkingDirectory = $env:CT_SHORTCUT_WORKDIR
$sc.IconLocation = "$($env:CT_SHORTCUT_TARGET),0"
$sc.Description = $env:CT_SHORTCUT_DESC
$sc.Save()
"#;

        let exe = std::env::current_exe()
            .map_err(|e| ShortcutError::TargetUnavailable(format!("无法获取当前程序路径：{e}")))?;
        let workdir = exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let desktop_dir = resolve_windows_desktop_dir()?;
        if !desktop_dir.exists() {
            std::fs::create_dir_all(&desktop_dir)?;
        }
        let link_path = build_shortcut_path(&desktop_dir, true);

        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                PS_CREATE_SHORTCUT,
            ])
            .env("CT_SHORTCUT_LINK", &link_path)
            .env("CT_SHORTCUT_TARGET", &exe)
            .env("CT_SHORTCUT_WORKDIR", &workdir)
            .env("CT_SHORTCUT_DESC", SHORTCUT_DESCRIPTION)
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(ShortcutError::CommandFailed(if stderr.is_empty() {
                format!("PowerShell 退出码 {:?}", output.status.code())
            } else {
                stderr
            }));
        }

        if !link_path.exists() {
            return Err(ShortcutError::CommandFailed(
                "快捷方式创建命令已执行，但未在桌面检测到目标 .lnk 文件".to_string(),
            ));
        }

        Ok(get_desktop_shortcut_status())
    }

    #[cfg(target_os = "macos")]
    {
        let target = resolve_macos_target_bundle().ok_or_else(|| {
            ShortcutError::TargetUnavailable(
                "当前运行于开发模式且「应用程序」中未检测到已安装的 创作工具箱 v2.app，请先安装应用包后再创建桌面快捷方式".to_string(),
            )
        })?;
        let desktop_dir = resolve_macos_desktop_dir()?;
        if !desktop_dir.exists() {
            std::fs::create_dir_all(&desktop_dir)?;
        }
        let link_path = build_shortcut_path(&desktop_dir, false);
        create_macos_symlink_at(&target, &link_path)?;
        Ok(get_desktop_shortcut_status())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Err(ShortcutError::UnsupportedPlatform(
            std::env::consts::OS.to_string(),
        ))
    }
}

pub fn remove_desktop_shortcut() -> Result<DesktopShortcutStatus, ShortcutError> {
    #[cfg(target_os = "windows")]
    {
        let desktop_dir = resolve_windows_desktop_dir()?;
        let link_path = build_shortcut_path(&desktop_dir, true);
        if link_path.exists() {
            std::fs::remove_file(&link_path)?;
        }
        Ok(get_desktop_shortcut_status())
    }

    #[cfg(target_os = "macos")]
    {
        let desktop_dir = resolve_macos_desktop_dir()?;
        let link_path = build_shortcut_path(&desktop_dir, false);
        remove_macos_symlink_at(&link_path)?;
        Ok(get_desktop_shortcut_status())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Err(ShortcutError::UnsupportedPlatform(
            std::env::consts::OS.to_string(),
        ))
    }
}

#[cfg(unix)]
pub fn create_macos_symlink_at(target: &Path, link_path: &Path) -> Result<(), ShortcutError> {
    if let Ok(meta) = std::fs::symlink_metadata(link_path) {
        if meta.file_type().is_symlink() {
            std::fs::remove_file(link_path)?;
        } else {
            return Err(ShortcutError::Conflict(format!(
                "桌面已存在同名的真实文件或应用副本（{}），为避免覆盖已中止操作",
                link_path.display()
            )));
        }
    }
    std::os::unix::fs::symlink(target, link_path)?;
    Ok(())
}

#[cfg(unix)]
pub fn remove_macos_symlink_at(link_path: &Path) -> Result<(), ShortcutError> {
    match std::fs::symlink_metadata(link_path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                std::fs::remove_file(link_path)?;
                Ok(())
            } else {
                Err(ShortcutError::Conflict(format!(
                    "桌面路径 {} 不是快捷方式替身，已拒绝删除以保护文件安全",
                    link_path.display()
                )))
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(ShortcutError::Io(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_macos_app_bundle_from_executable_path() {
        let exe =
            Path::new("/Applications/创作工具箱 v2.app/Contents/MacOS/creative-toolbox-desktop");
        assert_eq!(
            resolve_macos_app_bundle(exe),
            Some(PathBuf::from("/Applications/创作工具箱 v2.app"))
        );

        let dev_exe = Path::new("/Users/demo/project/v2/target/debug/creative-toolbox-desktop");
        assert_eq!(resolve_macos_app_bundle(dev_exe), None);
    }

    #[test]
    fn builds_platform_specific_shortcut_paths() {
        let desktop = Path::new("/tmp/Desktop");
        assert_eq!(
            build_shortcut_path(desktop, true),
            PathBuf::from("/tmp/Desktop/创作工具箱 v2.lnk")
        );
        assert_eq!(
            build_shortcut_path(desktop, false),
            PathBuf::from("/tmp/Desktop/创作工具箱 v2.app")
        );
    }

    #[cfg(unix)]
    #[test]
    fn creates_and_removes_unix_symlink_safely_without_clobbering_real_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let fake_app = tmp.path().join("创作工具箱 v2.app");
        std::fs::create_dir_all(&fake_app).unwrap();
        let desktop = tmp.path().join("Desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let link = build_shortcut_path(&desktop, false);

        create_macos_symlink_at(&fake_app, &link).unwrap();
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());

        // Re-creating over existing symlink succeeds cleanly
        create_macos_symlink_at(&fake_app, &link).unwrap();
        remove_macos_symlink_at(&link).unwrap();
        assert!(std::fs::symlink_metadata(&link).is_err());

        // Refuses to overwrite or delete a real directory at the same path
        std::fs::create_dir_all(&link).unwrap();
        assert!(matches!(
            create_macos_symlink_at(&fake_app, &link),
            Err(ShortcutError::Conflict(_))
        ));
        assert!(matches!(
            remove_macos_symlink_at(&link),
            Err(ShortcutError::Conflict(_))
        ));
    }
}
