use crate::StateError;
use serde::{de::DeserializeOwned, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tempfile::{Builder, NamedTempFile};

pub fn read_state<T: DeserializeOwned + Default>(path: &Path) -> Result<T, StateError> {
    #[cfg(windows)]
    let bytes = {
        let mut attempt = 0u32;
        loop {
            match fs::read(path) {
                Ok(b) => break b,
                Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
                Err(err)
                    if attempt < 8
                        && matches!(err.raw_os_error(), Some(5 | 32))
                        && !path.is_dir() =>
                {
                    attempt += 1;
                    std::thread::sleep(std::time::Duration::from_millis(5 * u64::from(attempt)));
                }
                Err(err) => return Err(err.into()),
            }
        }
    };
    #[cfg(not(windows))]
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(err) => return Err(err.into()),
    };
    Ok(serde_json::from_slice(&bytes)?)
}

/// Caller holds the data-directory lock throughout startup and subsequent edits.
pub fn load_or_recover<T: DeserializeOwned + Default>(
    path: &Path,
) -> Result<(T, Option<PathBuf>), StateError> {
    match read_state(path) {
        Ok(state) => Ok((state, None)),
        Err(StateError::Json(_)) => {
            let dir = path
                .parent()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "状态文件路径无效"))?;
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let mut backup = Builder::new()
                .prefix(&format!("{stem}.corrupt."))
                .suffix(".json")
                .tempfile_in(dir)?;
            io::copy(&mut File::open(path)?, &mut backup)?;
            backup.as_file().sync_all()?;
            let (_, backup_path) = backup.keep().map_err(|e| e.error)?;
            let state = T::default();
            // The original remains available until its backup has been saved.
            fs::remove_file(path)?;
            Ok((state, Some(backup_path)))
        }
        Err(err) => Err(err),
    }
}

pub fn save_state<T: Serialize>(path: &Path, value: &T) -> Result<(), StateError> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "状态文件路径无效"))?;
    fs::create_dir_all(dir)?;
    let mut file = NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.flush()?;
    file.as_file().sync_all()?;
    #[cfg(windows)]
    {
        let mut pending = file;
        let mut attempt = 0u32;
        loop {
            match pending.persist(path) {
                Ok(_) => return Ok(()),
                Err(err)
                    if attempt < 10
                        && matches!(err.error.raw_os_error(), Some(5 | 32))
                        && !path.is_dir() =>
                {
                    attempt += 1;
                    pending = err.file;
                    std::thread::sleep(std::time::Duration::from_millis(5 * u64::from(attempt)));
                }
                Err(err) => return Err(err.error.into()),
            }
        }
    }
    #[cfg(not(windows))]
    {
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

pub fn lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

fn directory_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !is_link(&meta) => Ok(true),
        Ok(_) => Err(io::Error::other("安装目标须为普通目录")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Restore the old tree if shutdown occurred between the two publication renames.
pub fn recover_publications(root: &Path) -> io::Result<()> {
    let lock = lock_file(&root.join(".publish.lock"))?;
    lock.lock()?;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|s| s.strip_prefix(".previous-"))
            .filter(|id| crate::manifest::is_valid_plugin_id(id))
        else {
            continue;
        };
        let target = root.join(id);
        if !directory_exists(&target)? && directory_exists(&entry.path())? {
            fs::rename(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Publish a validated directory on the same volume. The fixed rollback name lets a
/// later import recover after interruption between the two directory renames.
pub fn publish_directory(staged: &Path, root: &Path, id: &str) -> io::Result<()> {
    if !crate::manifest::is_valid_plugin_id(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "无效的安装目录 ID",
        ));
    }
    let lock = lock_file(&root.join(".publish.lock"))?;
    lock.lock()?;
    let target = root.join(id);
    let previous = root.join(format!(".previous-{id}"));
    if directory_exists(&previous)? {
        if directory_exists(&target)? {
            fs::remove_dir_all(&previous)?;
        } else {
            fs::rename(&previous, &target)?;
        }
    }
    let updating = directory_exists(&target)?;
    if updating {
        fs::rename(&target, &previous)?;
    }
    if let Err(err) = fs::rename(staged, &target) {
        if updating {
            fs::rename(&previous, &target)?;
        }
        return Err(err);
    }
    if updating {
        // Cleanup may be retried by the next publication (e.g. a Windows file handle).
        let _ = fs::remove_dir_all(previous);
    }
    Ok(())
}

pub fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginsState;
    use tempfile::tempdir;

    #[test]
    fn corrupt_bytes_survive_recovery_and_next_save() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("plugins-state.json");
        fs::write(&path, [0xff, 0x00]).unwrap();
        let (state, backup) = load_or_recover::<PluginsState>(&path).unwrap();
        save_state(&path, &state).unwrap();
        assert_eq!(fs::read(backup.unwrap()).unwrap(), [0xff, 0x00]);
        assert_eq!(read_state::<PluginsState>(&path).unwrap(), state);
    }

    #[test]
    fn io_failure_does_not_trigger_recovery() {
        let dir = tempdir().unwrap();
        assert!(matches!(
            load_or_recover::<PluginsState>(dir.path()),
            Err(StateError::Io(_))
        ));
    }

    #[test]
    fn concurrent_saves_leave_a_complete_document() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("state.json");
        save_state(&path, &vec![0u32; 256]).unwrap();
        std::thread::scope(|threads| {
            for i in 1..9 {
                let path = &path;
                threads.spawn(move || {
                    for _ in 0..8 {
                        save_state(path, &vec![i; 256]).unwrap();
                        let values = read_state::<Vec<u32>>(path).unwrap();
                        assert_eq!(values.len(), 256);
                        assert!(values.iter().all(|n| *n == values[0]));
                    }
                });
            }
        });
    }

    #[test]
    fn startup_restores_tree_after_interrupted_publication() {
        let root = tempdir().unwrap();
        let previous = root.path().join(".previous-tool");
        fs::create_dir(&previous).unwrap();
        fs::write(previous.join("version"), "old").unwrap();
        recover_publications(root.path()).unwrap();
        assert_eq!(fs::read(root.path().join("tool/version")).unwrap(), b"old");
        recover_publications(root.path()).unwrap();
    }

    #[test]
    fn publish_failure_restores_previous_version() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("tool")).unwrap();
        fs::write(root.join("tool/version"), "old").unwrap();
        assert!(publish_directory(&root.join("missing"), root, "tool").is_err());
        assert_eq!(fs::read(root.join("tool/version")).unwrap(), b"old");
    }
}
