use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(any(target_os = "macos", test))]
use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AipHostSyncState {
    UpToDate,
    UpdateAvailable,
    NotInstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AipHostSyncItem {
    pub app_name: String,
    pub plugins_dir: String,
    pub installed_aip_path: String,
    pub state: AipHostSyncState,
    pub installed_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AipSyncReport {
    pub bundled_available: bool,
    pub bundled_sha256: Option<String>,
    pub needs_attention: bool,
    pub hosts: Vec<AipHostSyncItem>,
}

pub fn sha256_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32768];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

fn locate_bundled_aip_binary(resources_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        resources_dir.join("native-extensions/illustrator-aip/CTTextRecovery.aip/Contents/MacOS/CTTextRecovery"),
        resources_dir.join("native-extensions/illustrator-aip/build/products/CTTextRecovery.aip/Contents/MacOS/CTTextRecovery"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Compares the bundled `CTTextRecovery.aip` binary inside this app against all installed
/// Adobe Illustrator plugin directories on macOS so users are gently notified after an app upgrade.
pub fn inspect_aip_sync_status(resources_dir: &Path) -> AipSyncReport {
    let bundled_sha256 = locate_bundled_aip_binary(resources_dir).and_then(|p| sha256_file(&p));
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut hosts: Vec<AipHostSyncItem> = Vec::new();

    #[cfg(target_os = "macos")]
    {
        if let Ok(entries) = fs::read_dir("/Applications") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with("Adobe Illustrator") {
                    continue;
                }
                let plugins_dir = if entry.path().join("Plug-ins.localized").is_dir() {
                    entry.path().join("Plug-ins.localized")
                } else if entry.path().join("Plug-ins").is_dir() {
                    entry.path().join("Plug-ins")
                } else {
                    continue;
                };
                let installed_aip = plugins_dir.join("CTTextRecovery.aip");
                let installed_bin = installed_aip.join("Contents/MacOS/CTTextRecovery");
                let installed_sha256 = sha256_file(&installed_bin);
                let state = match (&bundled_sha256, &installed_sha256) {
                    (_, None) => AipHostSyncState::NotInstalled,
                    (Some(b), Some(inst)) if b == inst => AipHostSyncState::UpToDate,
                    (Some(_), Some(_)) => AipHostSyncState::UpdateAvailable,
                    (None, Some(_)) => AipHostSyncState::UpToDate,
                };
                hosts.push(AipHostSyncItem {
                    app_name: name,
                    plugins_dir: plugins_dir.display().to_string(),
                    installed_aip_path: installed_aip.display().to_string(),
                    state,
                    installed_sha256,
                });
            }
        }
        hosts.sort_by(|a, b| b.app_name.cmp(&a.app_name));
    }

    let needs_attention = bundled_sha256.is_some()
        && hosts
            .iter()
            .any(|h| matches!(h.state, AipHostSyncState::UpdateAvailable));

    AipSyncReport {
        bundled_available: bundled_sha256.is_some(),
        bundled_sha256,
        needs_attention,
        hosts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_bundled_aip_binary_consistently() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join(
            "native-extensions/illustrator-aip/CTTextRecovery.aip/Contents/MacOS/CTTextRecovery",
        );
        fs::create_dir_all(bin.parent().unwrap()).unwrap();
        fs::write(&bin, b"fake-macho-binary-v2").unwrap();
        let h1 = sha256_file(&bin).unwrap();
        let h2 = locate_bundled_aip_binary(tmp.path())
            .and_then(|p| sha256_file(&p))
            .unwrap();
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64);
    }
}
