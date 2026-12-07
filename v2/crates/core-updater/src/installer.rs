use crate::manifest::UpdatePackageKind;
use crate::UpdaterError;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use tar::Archive;

pub const EXPECTED_BUNDLE_ID: &str = "io.creativetoolbox.v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyUpdateReceipt {
    pub should_exit_app: bool,
    pub dev_mode_staged: bool,
    pub target_app_path: Option<String>,
    pub staged_app_path: String,
    pub message: String,
}

fn is_safe_relative_path(path: &Path) -> bool {
    if path.is_absolute() {
        return false;
    }
    for comp in path.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return false;
        }
    }
    true
}

/// Safely unpacks a `.tar.gz` update archive into `extract_dir` while strictly preventing
/// path traversal and symlink escapes, then locates and validates the `.app` bundle.
pub fn extract_and_validate_macos_app(
    archive_path: &Path,
    extract_dir: &Path,
) -> Result<PathBuf, UpdaterError> {
    let staging = new_extraction_dir(extract_dir)?;
    let extract_root = staging.path();
    let file = File::open(archive_path)?;
    let gz = GzDecoder::new(file);
    let mut archive = Archive::new(gz.take(MAX_EXPANDED_BYTES + 32 * 1024 * 1024));

    let entries = archive
        .entries()
        .map_err(|e| UpdaterError::UnsafeArchive(format!("无法读取 tar 归档：{e}")))?;

    let mut total_bytes = 0;
    for (index, entry_res) in entries.enumerate() {
        let mut entry =
            entry_res.map_err(|e| UpdaterError::UnsafeArchive(format!("读取归档条目失败：{e}")))?;
        let rel_path = entry
            .path()
            .map_err(|e| UpdaterError::UnsafeArchive(format!("非法归档路径：{e}")))?
            .into_owned();
        if !is_safe_relative_path(&rel_path) {
            return Err(UpdaterError::UnsafeArchive(format!(
                "归档包含越界路径：{}",
                rel_path.display()
            )));
        }

        let entry_type = entry.header().entry_type();
        check_entry_budget(index, entry.size(), &mut total_bytes)?;
        if !(entry_type.is_file() || entry_type.is_dir()) {
            return Err(UpdaterError::UnsafeArchive(format!(
                "更新包只允许普通文件和目录：{}",
                rel_path.display()
            )));
        }
        let dst = extract_root.join(&rel_path);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        if entry_type.is_dir() {
            fs::create_dir_all(&dst)?;
        } else {
            let size = entry.size();
            let mode = entry
                .header()
                .mode()
                .map_err(|e| UpdaterError::UnsafeArchive(e.to_string()))?;
            let mut file = File::create_new(&dst)?;
            if std::io::copy(&mut entry.by_ref().take(size + 1), &mut file)? != size {
                return Err(UpdaterError::UnsafeArchive("tar 文件长度不匹配".into()));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(if mode & 0o111 != 0 {
                    0o755
                } else {
                    0o644
                }))?;
            }
            #[cfg(not(unix))]
            let _ = mode;
        }
    }

    // Find top-level `.app` bundle
    let mut found_apps = Vec::new();
    for entry in fs::read_dir(extract_root)?.flatten() {
        let p = entry.path();
        if p.is_dir() && p.extension().and_then(|e| e.to_str()) == Some("app") {
            found_apps.push(p);
        }
    }
    if found_apps.len() != 1 {
        return Err(UpdaterError::UnsafeArchive(format!(
            "归档根目录必须且只能包含一个 .app 应用包（实际发现 {} 个）",
            found_apps.len()
        )));
    }
    let app_bundle = found_apps.remove(0);
    validate_app_bundle(&app_bundle)?;
    let result = extract_dir.join(app_bundle.file_name().unwrap());
    fs::rename(staging.path(), extract_dir)?;
    Ok(result)
}

const MAX_EXPANDED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 32_768;

fn check_entry_budget(index: usize, size: u64, total: &mut u64) -> Result<(), UpdaterError> {
    *total = total.saturating_add(size);
    if index >= MAX_ENTRIES || *total > MAX_EXPANDED_BYTES {
        return Err(UpdaterError::UnsafeArchive(
            "解包条目数或总大小超过限制".into(),
        ));
    }
    Ok(())
}

pub fn private_staging_dir(parent: &Path) -> std::io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(".ct-update-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    builder.tempdir_in(parent)
}

pub fn validate_macos_version(app: &Path, expected: &str) -> Result<(), UpdaterError> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist"))
        .map_err(|e| UpdaterError::UnsafeArchive(e.to_string()))?;
    let actual = info
        .as_dictionary()
        .and_then(|d| d.get("CFBundleShortVersionString"))
        .and_then(plist::Value::as_string);
    if actual != Some(expected.trim().trim_start_matches(['v', 'V'])) {
        return Err(UpdaterError::IntegrityMismatch(
            "应用包版本与更新清单不一致".into(),
        ));
    }
    Ok(())
}

fn new_extraction_dir(destination: &Path) -> Result<tempfile::TempDir, UpdaterError> {
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    match fs::symlink_metadata(destination) {
        Ok(m) if m.is_dir() && fs::read_dir(destination)?.next().is_none() => {}
        Ok(_) => return Err(UpdaterError::UnsafeArchive("暂存目标已被占用".into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(private_staging_dir(parent)?)
}

fn validate_app_bundle(app_bundle: &Path) -> Result<(), UpdaterError> {
    let info = plist::Value::from_file(app_bundle.join("Contents/Info.plist"))
        .map_err(|e| UpdaterError::UnsafeArchive(format!("Info.plist 无效：{e}")))?;
    let field = |key: &str| info.as_dictionary()?.get(key)?.as_string();
    if field("CFBundleIdentifier") != Some(EXPECTED_BUNDLE_ID) {
        return Err(UpdaterError::UnsafeArchive(
            "应用包 Bundle ID 不匹配".into(),
        ));
    }
    let name = field("CFBundleExecutable")
        .filter(|s| Path::new(s).file_name().is_some_and(|n| n == *s))
        .ok_or_else(|| UpdaterError::UnsafeArchive("Info.plist 缺少有效的可执行文件名".into()))?;
    let meta = fs::symlink_metadata(app_bundle.join("Contents/MacOS").join(name))?;
    if !meta.is_file() {
        return Err(UpdaterError::UnsafeArchive(
            "应用包主程序必须是普通文件".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err(UpdaterError::UnsafeArchive(
                "应用包主程序缺少执行权限".into(),
            ));
        }
    }
    Ok(())
}

/// Prepares a verified update artifact according to the target platform & package kind.
/// - macOS `.app.tar.gz`: safely extracts and validates the `.app` bundle.
/// - Windows `.exe` / `.msi`: renames with proper extension inside `extract_dir` for native execution.
/// - Windows `.zip`: safely extracts rejecting path traversal and returns extracted folder.
pub fn prepare_staged_update(
    archive_path: &Path,
    extract_dir: &Path,
    kind: UpdatePackageKind,
) -> Result<PathBuf, UpdaterError> {
    match kind {
        UpdatePackageKind::AppTarGz => extract_and_validate_macos_app(archive_path, extract_dir),
        UpdatePackageKind::NsisExe | UpdatePackageKind::Msi => {
            let staging = new_extraction_dir(extract_dir)?;
            let ext = if kind == UpdatePackageKind::Msi {
                "msi"
            } else {
                "exe"
            };
            let dest = extract_dir.join(format!("creative-toolbox-setup.{ext}"));
            fs::copy(archive_path, staging.path().join(dest.file_name().unwrap()))?;
            fs::rename(staging.path(), extract_dir)?;
            Ok(dest)
        }
        UpdatePackageKind::Zip => extract_safe_zip_package(archive_path, extract_dir),
    }
}

pub fn extract_safe_zip_package(
    archive_path: &Path,
    extract_dir: &Path,
) -> Result<PathBuf, UpdaterError> {
    let staging = new_extraction_dir(extract_dir)?;
    let extract_root = staging.path();
    let file = File::open(archive_path)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| UpdaterError::UnsafeArchive(format!("无法读取 ZIP 归档：{e}")))?;

    let mut total = 0;
    for i in 0..zip.len() {
        let entry = zip
            .by_index(i)
            .map_err(|e| UpdaterError::UnsafeArchive(format!("读取 ZIP 条目失败：{e}")))?;
        let size = entry.size();
        check_entry_budget(i, size, &mut total)?;
        if entry
            .unix_mode()
            .is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000 | 0o040000))
        {
            return Err(UpdaterError::UnsafeArchive("ZIP 包含特殊文件".into()));
        }
        let Some(rel_path) = entry.enclosed_name() else {
            return Err(UpdaterError::UnsafeArchive(
                "ZIP 归档包含非法路径穿越条目".to_string(),
            ));
        };
        if !is_safe_relative_path(&rel_path) {
            return Err(UpdaterError::UnsafeArchive(format!(
                "ZIP 归档路径越界：{}",
                rel_path.display()
            )));
        }
        let dst = extract_root.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&dst)?;
        } else {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = File::create_new(&dst)?;
            if std::io::copy(&mut entry.take(size + 1), &mut out)? != size {
                return Err(UpdaterError::UnsafeArchive("ZIP 文件长度不匹配".into()));
            }
        }
    }
    fs::rename(staging.path(), extract_dir)?;
    Ok(extract_dir.to_owned())
}

/// Applies a verified staged update across macOS (`.app` atomic swap) and Windows (`.exe`/`.msi` installer).
pub fn apply_platform_staged_update(
    staged_path: &Path,
) -> Result<ApplyUpdateReceipt, UpdaterError> {
    #[cfg(target_os = "macos")]
    {
        spawn_macos_atomic_replace_and_relaunch(staged_path)
    }

    #[cfg(target_os = "windows")]
    {
        spawn_windows_installer_and_exit(staged_path)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = staged_path;
        Err(UpdaterError::UnsupportedPlatform(
            "自动安装当前支持 macOS 与 Windows".to_string(),
        ))
    }
}

#[cfg(target_os = "windows")]
pub fn spawn_windows_installer_and_exit(
    staged_path: &Path,
) -> Result<ApplyUpdateReceipt, UpdaterError> {
    let canon = fs::canonicalize(staged_path)?;
    let ext = canon
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "msi" {
        Command::new("msiexec")
            .arg("/i")
            .arg(&canon)
            .arg("/passive")
            .spawn()
            .map_err(|e| {
                UpdaterError::Io(std::io::Error::other(format!("启动 MSI 安装程序失败：{e}")))
            })?;
    } else if ext == "exe" {
        Command::new(&canon).spawn().map_err(|e| {
            UpdaterError::Io(std::io::Error::other(format!(
                "启动 Windows 安装程序失败：{e}"
            )))
        })?;
    } else {
        return Err(UpdaterError::UnsafeArchive(
            "Windows 更新包须为已校验的 .exe 或 .msi 安装程序".to_string(),
        ));
    }

    Ok(ApplyUpdateReceipt {
        should_exit_app: true,
        dev_mode_staged: false,
        target_app_path: None,
        staged_app_path: canon.display().to_string(),
        message: "已启动 Windows 新版安装程序，即将退出当前版本以完成升级".to_string(),
    })
}

/// Resolves the `.app` bundle enclosing the currently running executable, if running as a macOS app bundle.
pub fn resolve_current_macos_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let macos_dir = exe.parent()?;
    if macos_dir.file_name().and_then(|n| n.to_str()) != Some("MacOS") {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name().and_then(|n| n.to_str()) != Some("Contents") {
        return None;
    }
    let app_dir = contents_dir.parent()?;
    if app_dir.extension().and_then(|e| e.to_str()) == Some("app") {
        Some(app_dir.to_path_buf())
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
const REPLACE_AND_OPEN: &str = r#"
set -eu
pid=$1
target=$2
work=$3
launcher=$4
attempt=0
while kill -0 "$pid" 2>/dev/null; do
    if [ "$attempt" -ge 100 ]; then /bin/rm -rf "$work"; exit 1; fi
    /bin/sleep 0.1
    attempt=$((attempt + 1))
done
/bin/mv "$target" "$work/previous.app" || exit 1
if /bin/mv "$work/prepared.app" "$target"; then
    if "$launcher" -n "$target"; then /bin/rm -rf "$work"; exit 0; fi
    /bin/mv "$target" "$work/failed.app" || exit 1
fi
/bin/mv "$work/previous.app" "$target" || exit 1
"$launcher" -n "$target" || true
/bin/rm -rf "$work"
exit 1
"#;

/// Copies the complete replacement onto the destination volume before arranging the swap.
pub fn spawn_macos_atomic_replace_and_relaunch(
    staged_app: &Path,
) -> Result<ApplyUpdateReceipt, UpdaterError> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = staged_app;
        return Err(UpdaterError::UnsupportedPlatform(
            "自动替换与热重启当前仅支持 macOS".to_string(),
        ));
    }

    #[cfg(target_os = "macos")]
    {
        let canon_staged = fs::canonicalize(staged_app)?;
        validate_app_bundle(&canon_staged)?;

        let Some(current_app) = resolve_current_macos_app_bundle() else {
            return Ok(ApplyUpdateReceipt {
                should_exit_app: false,
                dev_mode_staged: true,
                target_app_path: None,
                staged_app_path: canon_staged.display().to_string(),
                message: "当前处于开发调试运行模式，已完成下载、SHA-256 校验与解包演练，但不会覆盖开发目录。"
                    .to_string(),
            });
        };

        let target_str = current_app.display().to_string();
        let staged_str = canon_staged.display().to_string();
        let parent = current_app
            .parent()
            .ok_or_else(|| UpdaterError::UnsafeArchive("应用路径无父目录".into()))?;
        let work = private_staging_dir(parent)?;
        let prepared = work.path().join("prepared.app");
        let status = Command::new("/usr/bin/ditto")
            .arg(&canon_staged)
            .arg(&prepared)
            .status()?;
        if !status.success() {
            return Err(std::io::Error::other("预复制应用失败").into());
        }
        validate_app_bundle(&prepared)?;
        Command::new("/bin/sh")
            .args(["-c", REPLACE_AND_OPEN, "ct-update"])
            .arg(std::process::id().to_string())
            .arg(&current_app)
            .arg(work.path())
            .arg("/usr/bin/open")
            .stdin(std::process::Stdio::null())
            .spawn()?;
        let _ = work.keep();
        Ok(ApplyUpdateReceipt {
            should_exit_app: true,
            dev_mode_staged: false,
            target_app_path: Some(target_str),
            staged_app_path: staged_str,
            message: "已就绪，即将退出并自动重启进入新版本".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    #[test]
    fn preserves_existing_staging_on_invalid_input_and_limits_expansion() {
        let tmp = tempfile::tempdir().unwrap();
        let existing = tmp.path().join("staged");
        fs::create_dir(&existing).unwrap();
        fs::write(existing.join("previous"), b"keep").unwrap();
        assert!(prepare_staged_update(
            &tmp.path().join("missing"),
            &existing,
            UpdatePackageKind::Msi
        )
        .is_err());
        assert_eq!(fs::read(existing.join("previous")).unwrap(), b"keep");
        assert!(check_entry_budget(MAX_ENTRIES, 0, &mut 0).is_err());
        assert!(check_entry_budget(0, MAX_EXPANDED_BYTES, &mut 1).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn replacement_rolls_back_when_launch_fails_and_commits_on_success() {
        for (launcher, expected) in [("/usr/bin/false", "old"), ("/usr/bin/true", "new")] {
            let dir = tempfile::tempdir().unwrap();
            let target = dir.path().join("Test app.app");
            let work = dir.path().join("work");
            fs::create_dir(&work).unwrap();
            fs::write(&target, "old").unwrap();
            fs::write(work.join("prepared.app"), "new").unwrap();
            let status = Command::new("/bin/sh")
                .args(["-c", REPLACE_AND_OPEN, "ct-test", "2147483647"])
                .arg(&target)
                .arg(&work)
                .arg(launcher)
                .status()
                .unwrap();
            assert_eq!(status.success(), expected == "new");
            assert_eq!(fs::read_to_string(&target).unwrap(), expected);
            assert!(!work.exists());
        }
    }

    #[test]
    fn rejects_tar_with_path_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let archive_path = tmp.path().join("evil.tar.gz");
        {
            let file = File::create(&archive_path).unwrap();
            let enc = GzEncoder::new(file, Compression::default());
            let mut builder = tar::Builder::new(enc);
            let mut header = tar::Header::new_gnu();
            let data = b"evil";
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            // Craft a raw path traversal header directly
            let name_bytes = b"../escaped.txt";
            header.as_gnu_mut().unwrap().name[..name_bytes.len()].copy_from_slice(name_bytes);
            header.set_cksum();
            builder.append(&header, &data[..]).unwrap();
            builder.finish().unwrap();
        }
        let err =
            extract_and_validate_macos_app(&archive_path, &tmp.path().join("out")).unwrap_err();
        assert!(matches!(err, UpdaterError::UnsafeArchive(_)));
    }

    #[test]
    fn extracts_and_validates_legitimate_app_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        let archive_path = tmp.path().join("good.tar.gz");
        {
            let file = File::create(&archive_path).unwrap();
            let enc = GzEncoder::new(file, Compression::default());
            let mut builder = tar::Builder::new(enc);

            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{EXPECTED_BUNDLE_ID}</string>
<key>CFBundleExecutable</key><string>creative-toolbox-desktop</string>
</dict></plist>"#
            );
            let mut h1 = tar::Header::new_gnu();
            h1.set_size(plist.len() as u64);
            h1.set_mode(0o644);
            h1.set_cksum();
            builder
                .append_data(
                    &mut h1,
                    "CreativeToolbox.app/Contents/Info.plist",
                    plist.as_bytes(),
                )
                .unwrap();

            let bin = b"#!/bin/sh\necho ok\n";
            let mut h2 = tar::Header::new_gnu();
            h2.set_size(bin.len() as u64);
            h2.set_mode(0o755);
            h2.set_cksum();
            builder
                .append_data(
                    &mut h2,
                    "CreativeToolbox.app/Contents/MacOS/creative-toolbox-desktop",
                    &bin[..],
                )
                .unwrap();
            builder.finish().unwrap();
        }

        let extracted =
            extract_and_validate_macos_app(&archive_path, &tmp.path().join("out")).unwrap();
        assert!(extracted.ends_with("CreativeToolbox.app"));
    }

    #[test]
    fn stages_windows_nsis_and_msi_installers_with_proper_extensions() {
        let tmp = tempfile::tempdir().unwrap();
        let fake_exe = tmp.path().join("verified.part");
        fs::write(&fake_exe, b"MZ-fake-nsis-setup").unwrap();

        let staged_exe = prepare_staged_update(
            &fake_exe,
            &tmp.path().join("out-exe"),
            UpdatePackageKind::NsisExe,
        )
        .unwrap();
        assert!(staged_exe.is_file());
        assert_eq!(staged_exe.extension().and_then(|e| e.to_str()), Some("exe"));

        let staged_msi = prepare_staged_update(
            &fake_exe,
            &tmp.path().join("out-msi"),
            UpdatePackageKind::Msi,
        )
        .unwrap();
        assert!(staged_msi.is_file());
        assert_eq!(staged_msi.extension().and_then(|e| e.to_str()), Some("msi"));
    }
}
