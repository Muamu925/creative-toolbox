use crate::catalog::RuntimeSpec;
use crate::RuntimeError;
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use tar::Archive;
use zip::ZipArchive;

pub fn compute_sha256(path: &Path) -> Result<String, RuntimeError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn verify_sha256(path: &Path, expected_hex: &str) -> Result<(), RuntimeError> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    let actual = compute_sha256(path)?;
    if actual != expected {
        return Err(RuntimeError::Sha256Mismatch { expected, actual });
    }
    Ok(())
}

const MAX_DOWNLOAD: u64 = 256 * 1024 * 1024;
const MAX_EXTRACTED: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 8192;

fn validate_relative_entry_path(path: &Path) -> Result<PathBuf, RuntimeError> {
    let invalid = || RuntimeError::UnsafeArchivePath(path.display().to_string());
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => (),
            Component::Normal(part) => {
                let name = part.to_str().ok_or_else(invalid)?;
                let base = name
                    .split('.')
                    .next()
                    .unwrap_or("")
                    .trim_end()
                    .to_ascii_lowercase();
                if name.ends_with(['.', ' '])
                    || name.contains([':', '\\', '"', '*', '?', '<', '>', '|'])
                    || name.chars().any(char::is_control)
                    || matches!(
                        base.as_str(),
                        "con" | "nul" | "prn" | "aux" | "conin$" | "conout$"
                    )
                    || (base.len() == 4
                        && (base.starts_with("com") || base.starts_with("lpt"))
                        && base.as_bytes()[3].is_ascii_digit())
                {
                    return Err(invalid());
                }
                clean.push(part);
            }
            _ => return Err(invalid()),
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(invalid());
    }
    Ok(clean)
}

fn copy_limited(input: &mut impl Read, out: &mut File, limit: u64) -> Result<u64, RuntimeError> {
    let n = io::copy(&mut input.take(limit + 1), out)?;
    if n > limit {
        return Err(RuntimeError::InvalidInput("文件大小超过上限".into()));
    }
    Ok(n)
}

fn extract_file(
    input: &mut impl Read,
    path: &Path,
    size: u64,
    remaining: &mut u64,
) -> Result<(), RuntimeError> {
    if size > *remaining {
        return Err(RuntimeError::Archive("归档展开体积超过上限".into()));
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let n = copy_limited(input, &mut File::create_new(path)?, size)?;
    if n != size {
        return Err(RuntimeError::Archive("条目大小与文件头不符".into()));
    }
    *remaining -= n;
    Ok(())
}

/// Extract in a private staging directory, then publish into a new or empty destination.
pub fn extract_archive_safely(
    archive_path: &Path,
    archive_type: &str,
    dest_dir: &Path,
) -> Result<(), RuntimeError> {
    let parent = dest_dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if fs::metadata(archive_path)?.len() > MAX_DOWNLOAD {
        return Err(RuntimeError::Archive("归档体积超过上限".into()));
    }
    fs::create_dir_all(parent)?;
    let staging = tempfile::Builder::new()
        .prefix(".extract-")
        .tempdir_in(parent)?;
    let mut remaining = MAX_EXTRACTED;
    let file = File::open(archive_path)?;
    match archive_type {
        "zip" => {
            let mut archive =
                ZipArchive::new(file).map_err(|e| RuntimeError::Archive(e.to_string()))?;
            if archive.len() > MAX_ENTRIES {
                return Err(RuntimeError::Archive("归档条目过多".into()));
            }
            for i in 0..archive.len() {
                let mut entry = archive
                    .by_index(i)
                    .map_err(|e| RuntimeError::Archive(e.to_string()))?;
                let path = staging
                    .path()
                    .join(validate_relative_entry_path(Path::new(entry.name()))?);
                let kind = entry.unix_mode().unwrap_or(0) & 0o170000;
                if !matches!(kind, 0 | 0o040000 | 0o100000) {
                    return Err(RuntimeError::Archive("仅支持普通文件和目录".into()));
                }
                if entry.is_dir() {
                    fs::create_dir_all(path)?;
                } else {
                    let size = entry.size();
                    extract_file(&mut entry, &path, size, &mut remaining)?;
                }
            }
        }
        "tar.gz" => {
            // Count the full TAR stream, including extension headers and padding.
            let mut archive =
                Archive::new(GzDecoder::new(file).take(MAX_EXTRACTED + 16 * 1024 * 1024));
            for (i, entry) in archive.entries()?.enumerate() {
                if i >= MAX_ENTRIES {
                    return Err(RuntimeError::Archive("归档条目过多".into()));
                }
                let mut entry = entry?;
                let kind = entry.header().entry_type();
                let raw = entry.path()?;
                if kind.is_dir() && raw.as_ref() == Path::new(".") {
                    continue;
                }
                let path = staging.path().join(validate_relative_entry_path(&raw)?);
                if kind.is_dir() {
                    fs::create_dir_all(path)?;
                } else if kind.is_file() {
                    let size = entry.size();
                    extract_file(&mut entry, &path, size, &mut remaining)?;
                } else {
                    return Err(RuntimeError::Archive("仅支持普通文件和目录".into()));
                }
            }
            if archive.into_inner().limit() == 0 {
                return Err(RuntimeError::Archive("归档元数据和文件总量超过上限".into()));
            }
        }
        other => return Err(RuntimeError::Archive(format!("不支持的归档格式：{other}"))),
    }
    match fs::symlink_metadata(dest_dir) {
        Ok(meta) if meta.is_dir() && !core_plugin::storage::is_link(&meta) => {
            fs::remove_dir(dest_dir)?
        }
        Ok(_) => {
            return Err(RuntimeError::UnsafeArchivePath(
                dest_dir.display().to_string(),
            ))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    fs::rename(staging.path(), dest_dir)?;
    Ok(())
}

pub fn install_runtime_from_url(
    spec: &RuntimeSpec,
    platform_key: &str,
    install_root: &Path,
) -> Result<PathBuf, RuntimeError> {
    let asset = spec.platforms.get(platform_key).ok_or_else(|| {
        RuntimeError::BinaryNotFound(format!("{} 未提供 {} 安装包", spec.id, platform_key))
    })?;
    if !core_plugin::manifest::is_valid_plugin_id(&spec.id) {
        return Err(RuntimeError::InvalidInput("无效的引擎 ID".into()));
    }
    let binary_subpath = validate_relative_entry_path(Path::new(&asset.binary_subpath))?;
    let expected = asset
        .sha256
        .as_deref()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| RuntimeError::InvalidInput("安装包缺少有效的 SHA-256".into()))?;
    let url = reqwest::Url::parse(&asset.url).map_err(|e| RuntimeError::Http(e.to_string()))?;
    if url.scheme() != "https" {
        return Err(RuntimeError::InvalidInput("安装包必须使用 HTTPS".into()));
    }

    fs::create_dir_all(install_root)?;
    let staging = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(install_root)?;
    let download = staging.path().join("download.pkg");
    use std::time::Duration;
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| RuntimeError::Http(e.to_string()))?;
    let mut response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| RuntimeError::Http(e.to_string()))?;
    if response.content_length().is_some_and(|n| n > MAX_DOWNLOAD) {
        return Err(RuntimeError::InvalidInput("下载体积超过上限".into()));
    }
    copy_limited(
        &mut response,
        &mut File::create_new(&download)?,
        MAX_DOWNLOAD,
    )?;
    publish_download(
        &spec.id,
        &asset.archive_type,
        &binary_subpath,
        expected,
        staging.path(),
        install_root,
    )
}

fn publish_download(
    id: &str,
    archive_type: &str,
    binary_subpath: &Path,
    expected: &str,
    staging: &Path,
    install_root: &Path,
) -> Result<PathBuf, RuntimeError> {
    let download = staging.join("download.pkg");
    verify_sha256(&download, expected)?;
    let extracted = staging.join("extracted");
    let bin = extracted.join(binary_subpath);
    if archive_type == "binary" {
        fs::create_dir_all(bin.parent().unwrap())?;
        fs::rename(download, &bin)?;
    } else {
        extract_archive_safely(&download, archive_type, &extracted)?;
    }
    if !bin.is_file() {
        return Err(RuntimeError::BinaryNotFound(bin.display().to_string()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755))?;
    }
    core_plugin::storage::publish_directory(&extracted, install_root, id)?;
    Ok(install_root.join(id).join(binary_subpath))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    #[test]
    fn verifies_sha256_pass_and_fail() {
        let tmp = tempdir().unwrap();
        let file = tmp.path().join("hello.txt");
        fs::write(&file, b"creative-toolbox-v2").unwrap();

        let digest = compute_sha256(&file).unwrap();
        verify_sha256(&file, &digest).unwrap();
        assert!(matches!(
            verify_sha256(&file, "0000000000000000"),
            Err(RuntimeError::Sha256Mismatch { .. })
        ));
    }

    #[test]
    fn blocks_zip_slip_traversal_entries() {
        let tmp = tempdir().unwrap();
        let zip_path = tmp.path().join("evil.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("../escape.txt", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"boom").unwrap();
            writer.finish().unwrap();
        }

        let dest = tmp.path().join("out");
        let err = extract_archive_safely(&zip_path, "zip", &dest).unwrap_err();
        assert!(matches!(err, RuntimeError::UnsafeArchivePath(_)));
        assert!(!tmp.path().join("escape.txt").exists());
    }

    #[test]
    fn extracts_valid_zip_safely() {
        let tmp = tempdir().unwrap();
        let zip_path = tmp.path().join("good.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("bin/tool.txt", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"ok").unwrap();
            writer.finish().unwrap();
        }

        let dest = tmp.path().join("out");
        extract_archive_safely(&zip_path, "zip", &dest).unwrap();
        assert_eq!(fs::read_to_string(dest.join("bin/tool.txt")).unwrap(), "ok");
    }
}

#[cfg(test)]
mod archive_tests {
    use super::*;
    use crate::{default_runtime_specs, RuntimePlatformAsset};
    use std::io::Cursor;
    use tempfile::tempdir;

    #[test]
    fn rejects_tar_links_without_publishing_a_partial_tree() {
        let dir = tempdir().unwrap();
        for kind in [tar::EntryType::Symlink, tar::EntryType::Link] {
            let archive = dir.path().join("test.tar.gz");
            let encoder = flate2::write::GzEncoder::new(
                File::create(&archive).unwrap(),
                flate2::Compression::default(),
            );
            let mut writer = tar::Builder::new(encoder);
            let mut header = tar::Header::new_gnu();
            header.set_size(4);
            writer
                .append_data(&mut header, "readme", &b"demo"[..])
                .unwrap();
            let mut link = tar::Header::new_gnu();
            link.set_entry_type(kind);
            link.set_size(0);
            writer.append_link(&mut link, "shortcut", "readme").unwrap();
            writer.into_inner().unwrap().finish().unwrap();
            let destination = dir.path().join("expanded");
            assert!(extract_archive_safely(&archive, "tar.gz", &destination).is_err());
            assert!(!destination.exists());
        }
    }

    #[test]
    fn stream_limit_is_checked_without_a_declared_size() {
        let dir = tempdir().unwrap();
        let mut output = File::create(dir.path().join("pkg")).unwrap();
        assert!(copy_limited(&mut Cursor::new([0; 5]), &mut output, 4).is_err());
        assert_eq!(
            copy_limited(&mut Cursor::new([0; 4]), &mut output, 4).unwrap(),
            4
        );
    }

    #[test]
    fn verified_package_upgrades_only_after_checking_binary() {
        let root = tempdir().unwrap();
        let staging = tempdir().unwrap();
        let package = staging.path().join("download.pkg");
        let mut writer = zip::ZipWriter::new(File::create(&package).unwrap());
        writer
            .start_file("bin/tool", zip::write::SimpleFileOptions::default())
            .unwrap();
        io::Write::write_all(&mut writer, b"new").unwrap();
        writer.finish().unwrap();
        let output = root.path().join("test-tool/bin/tool");
        fs::create_dir_all(output.parent().unwrap()).unwrap();
        fs::write(&output, "old").unwrap();
        let digest = compute_sha256(&package).unwrap();
        let install = |path: &str, sha: &str| {
            publish_download(
                "test-tool",
                "zip",
                Path::new(path),
                sha,
                staging.path(),
                root.path(),
            )
        };
        assert!(matches!(
            install("bin/tool", &"0".repeat(64)),
            Err(RuntimeError::Sha256Mismatch { .. })
        ));
        assert!(matches!(
            install("missing", &digest),
            Err(RuntimeError::BinaryNotFound(_))
        ));
        assert_eq!(fs::read(&output).unwrap(), b"old");
        // A new installation attempt always uses a fresh private staging directory.
        let second = tempdir().unwrap();
        fs::copy(package, second.path().join("download.pkg")).unwrap();
        assert_eq!(
            publish_download(
                "test-tool",
                "zip",
                Path::new("bin/tool"),
                &digest,
                second.path(),
                root.path()
            )
            .unwrap(),
            output
        );
        assert_eq!(fs::read(output).unwrap(), b"new");
    }

    #[test]
    fn incomplete_or_invalid_asset_specs_fail_before_download() {
        let dir = tempdir().unwrap();
        let mut spec = default_runtime_specs()
            .into_iter()
            .find(|s| s.id == "ffmpeg")
            .unwrap();
        spec.platforms.insert(
            "test".into(),
            RuntimePlatformAsset {
                url: "https://example.invalid/tool".into(),
                archive_type: "binary".into(),
                binary_subpath: "bin/tool".into(),
                sha256: None,
            },
        );
        let root = dir.path().join("runtimes");
        assert!(matches!(
            install_runtime_from_url(&spec, "test", &root),
            Err(RuntimeError::InvalidInput(_))
        ));
        let asset = spec.platforms.get_mut("test").unwrap();
        asset.sha256 = Some("0".repeat(64));
        asset.binary_subpath = "../tool".into();
        assert!(matches!(
            install_runtime_from_url(&spec, "test", &root),
            Err(RuntimeError::UnsafeArchivePath(_))
        ));
        assert!(!root.exists());
    }
}
