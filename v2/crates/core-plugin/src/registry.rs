use crate::manifest::{ManifestError, PluginManifest};
use crate::state::{effective_config, PluginsState};
use crate::storage::{is_link, publish_directory};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const MANIFEST_FILE_NAME: &str = "ct-plugin.json";

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("源目录不存在或不是目录：{0}")]
    InvalidSourceDir(PathBuf),
    #[error("源目录中缺少 {MANIFEST_FILE_NAME}：{0}")]
    MissingManifest(PathBuf),
    #[error("插件清单校验失败：{0}")]
    Manifest(#[from] ManifestError),
    #[error("拒绝导入包含符号链接的路径：{0}")]
    SymlinkNotAllowed(PathBuf),
    #[error("插件目录超过导入大小、数量或深度上限")]
    ImportLimit,
    #[error("文件操作失败：{0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSource {
    Builtin,
    User,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginRecord {
    pub manifest: PluginManifest,
    pub source: PluginSource,
    pub root_dir: PathBuf,
    pub enabled: bool,
    pub config: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginLoadError {
    pub dir: PathBuf,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginRegistry {
    pub plugins: Vec<PluginRecord>,
    pub load_errors: Vec<PluginLoadError>,
}

impl PluginRegistry {
    pub fn scan(builtin_dir: Option<&Path>, user_plugins_dir: &Path, state: &PluginsState) -> Self {
        let mut by_id: BTreeMap<String, PluginRecord> = BTreeMap::new();
        let mut load_errors = Vec::new();

        if let Some(dir) = builtin_dir {
            scan_root(
                dir,
                PluginSource::Builtin,
                state,
                &mut by_id,
                &mut load_errors,
            );
        }
        scan_root(
            user_plugins_dir,
            PluginSource::User,
            state,
            &mut by_id,
            &mut load_errors,
        );

        let mut plugins: Vec<PluginRecord> = by_id.into_values().collect();
        plugins.sort_by(|a, b| {
            a.manifest
                .category
                .cmp(&b.manifest.category)
                .then_with(|| a.manifest.name.cmp(&b.manifest.name))
                .then_with(|| a.manifest.id.cmp(&b.manifest.id))
        });

        Self {
            plugins,
            load_errors,
        }
    }

    pub fn get(&self, plugin_id: &str) -> Option<&PluginRecord> {
        self.plugins.iter().find(|p| p.manifest.id == plugin_id)
    }

    pub fn match_files(&self, extensions: &[String]) -> Vec<&PluginRecord> {
        let normalized: HashSet<String> = extensions
            .iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        if normalized.is_empty() {
            return Vec::new();
        }
        self.plugins
            .iter()
            .filter(|record| {
                record.enabled
                    && record
                        .manifest
                        .accepted_extensions
                        .iter()
                        .any(|ext| normalized.contains(ext))
            })
            .collect()
    }
}

fn scan_root(
    root: &Path,
    source: PluginSource,
    state: &PluginsState,
    by_id: &mut BTreeMap<String, PluginRecord>,
    load_errors: &mut Vec<PluginLoadError>,
) {
    if !root.exists() || !root.is_dir() {
        return;
    }
    let entries = match fs::read_dir(root) {
        Ok(e) => e,
        Err(err) => {
            load_errors.push(PluginLoadError {
                dir: root.to_path_buf(),
                reason: format!("无法读取插件目录：{err}"),
            });
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.starts_with('.') {
                continue;
            }
        }
        let manifest_path = path.join(MANIFEST_FILE_NAME);
        if !manifest_path.exists() {
            continue;
        }
        let raw = match fs::symlink_metadata(&path).and_then(|m| {
            if is_link(&m) {
                Err(io::Error::other("插件目录为链接"))
            } else {
                read_manifest(&manifest_path)
            }
        }) {
            Ok(text) => text,
            Err(err) => {
                load_errors.push(PluginLoadError {
                    dir: path,
                    reason: format!("读取 {MANIFEST_FILE_NAME} 失败：{err}"),
                });
                continue;
            }
        };
        match PluginManifest::from_json_str(&raw) {
            Ok(manifest) => {
                let enabled = state.is_enabled(&manifest);
                let config = effective_config(&manifest, state);
                let id = manifest.id.clone();
                by_id.insert(
                    id,
                    PluginRecord {
                        manifest,
                        source,
                        root_dir: path,
                        enabled,
                        config,
                    },
                );
            }
            Err(err) => {
                load_errors.push(PluginLoadError {
                    dir: path,
                    reason: err.to_string(),
                });
            }
        }
    }
}

pub fn import_local_plugin(
    source_dir: &Path,
    user_plugins_dir: &Path,
) -> Result<PluginManifest, RegistryError> {
    let meta = fs::symlink_metadata(source_dir)?;
    if !meta.is_dir() || is_link(&meta) {
        return Err(RegistryError::InvalidSourceDir(source_dir.to_owned()));
    }
    let source = source_dir.canonicalize()?;
    fs::create_dir_all(user_plugins_dir)?;
    let root = user_plugins_dir.canonicalize()?;
    if root.starts_with(&source) {
        return Err(RegistryError::InvalidSourceDir(source));
    }
    let staging = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(&root)?;
    copy_dir_no_symlinks(&source, staging.path(), 0, &mut ImportBudget::default())?;
    let manifest_path = staging.path().join(MANIFEST_FILE_NAME);
    if !manifest_path.is_file() {
        return Err(RegistryError::MissingManifest(source));
    }
    let manifest = PluginManifest::from_json_str(&read_manifest(&manifest_path)?)?;
    publish_directory(staging.path(), &root, &manifest.id)?;
    Ok(manifest)
}

const MAX_MANIFEST: u64 = 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_BYTES: u64 = 128 * 1024 * 1024;

fn read_manifest(path: &Path) -> io::Result<String> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || is_link(&meta) || meta.len() > MAX_MANIFEST {
        return Err(io::Error::other("清单须为不超过 1 MiB 的普通文件"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_MANIFEST + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err(io::Error::other("清单超过 1 MiB"));
    }
    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[derive(Default)]
struct ImportBudget {
    entries: usize,
    bytes: u64,
}

fn copy_dir_no_symlinks(
    src: &Path,
    dst: &Path,
    depth: usize,
    budget: &mut ImportBudget,
) -> Result<(), RegistryError> {
    if depth > 32 {
        return Err(RegistryError::ImportLimit);
    }
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        budget.entries += 1;
        if budget.entries > MAX_ENTRIES {
            return Err(RegistryError::ImportLimit);
        }
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if is_link(&meta) {
            return Err(RegistryError::SymlinkNotAllowed(path));
        }
        let target = dst.join(entry.file_name());
        if meta.is_dir() {
            fs::create_dir(&target)?;
            copy_dir_no_symlinks(&path, &target, depth + 1, budget)?;
        } else if meta.is_file() {
            let remaining = MAX_BYTES - budget.bytes;
            if meta.len() > remaining {
                return Err(RegistryError::ImportLimit);
            }
            let mut input = fs::File::open(&path)?.take(remaining + 1);
            let mut out = fs::File::create_new(&target)?;
            let copied = io::copy(&mut input, &mut out)?;
            if copied > remaining {
                return Err(RegistryError::ImportLimit);
            }
            budget.bytes += copied;
            fs::set_permissions(target, meta.permissions())?;
        } else {
            return Err(io::Error::other("仅支持普通文件和目录").into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_manifest(dir: &Path, id: &str, name: &str, exts: &[&str]) {
        fs::create_dir_all(dir).unwrap();
        let exts_json = serde_json::to_string(exts).unwrap();
        let json = format!(
            r#"{{
              "schema_version": 1,
              "id": "{id}",
              "name": "{name}",
              "version": "1.0.0",
              "description": "demo",
              "author": "tester",
              "license": "MIT",
              "kind": "cli-tool",
              "category": "测试",
              "accepted_extensions": {exts_json},
              "action": {{
                "type": "cli",
                "binary": "builtin:image-inspect",
                "args_template": ["--input", "{{{{input}}}}"]
              }}
            }}"#
        );
        fs::write(dir.join(MANIFEST_FILE_NAME), json).unwrap();
    }

    #[test]
    fn scans_builtin_and_user_override_and_collects_errors() {
        let tmp = tempdir().unwrap();
        let builtin = tmp.path().join("builtin");
        let user = tmp.path().join("user");

        write_manifest(&builtin.join("tool-a"), "tool-a", "内置 A", &["png"]);
        write_manifest(
            &user.join("tool-a"),
            "tool-a",
            "用户覆盖 A",
            &["png", "jpg"],
        );
        write_manifest(&user.join("tool-b"), "tool-b", "用户 B", &["svg"]);

        let broken = user.join("broken-plugin");
        fs::create_dir_all(&broken).unwrap();
        fs::write(broken.join(MANIFEST_FILE_NAME), "{ not valid json").unwrap();

        let state = PluginsState::default();
        let registry = PluginRegistry::scan(Some(&builtin), &user, &state);
        assert_eq!(registry.plugins.len(), 2);
        assert_eq!(registry.load_errors.len(), 1);

        let a = registry.get("tool-a").unwrap();
        assert_eq!(a.source, PluginSource::User);
        assert_eq!(a.manifest.name, "用户覆盖 A");

        let matched = registry.match_files(&[".JPG".to_string()]);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].manifest.id, "tool-a");
    }

    #[test]
    fn imports_local_plugin_safely() {
        let tmp = tempdir().unwrap();
        let external_src = tmp.path().join("ext-src");
        let user_plugins = tmp.path().join("user-plugins");
        write_manifest(&external_src, "imported-demo", "导入示例", &["png"]);
        fs::write(external_src.join("notes.txt"), "hello").unwrap();

        let imported = import_local_plugin(&external_src, &user_plugins).unwrap();
        assert_eq!(imported.id, "imported-demo");
        assert!(user_plugins
            .join("imported-demo")
            .join("notes.txt")
            .is_file());

        let reg = PluginRegistry::scan(None, &user_plugins, &PluginsState::default());
        assert!(reg.get("imported-demo").is_some());
    }
}

#[cfg(test)]
mod import_limits {
    use super::*;
    #[test]
    fn rejects_recursive_source_and_oversized_import_without_replacing_plugin() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugins");
        assert!(import_local_plugin(dir.path(), &root).is_err());
        let source = dir.path().join("source");
        fs::create_dir(&source).unwrap();
        fs::write(
            source.join(MANIFEST_FILE_NAME),
            include_bytes!("../../../plugins/image-inspector/ct-plugin.json"),
        )
        .unwrap();
        import_local_plugin(&source, &root).unwrap();
        fs::File::create(source.join("extra"))
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        assert!(matches!(
            import_local_plugin(&source, &root),
            Err(RegistryError::ImportLimit)
        ));
        assert!(root
            .join("image-inspector")
            .join(MANIFEST_FILE_NAME)
            .is_file());
        assert!(!root.join("image-inspector/extra").exists());
    }

    #[cfg(unix)]
    #[test]
    fn linked_manifest_is_rejected_by_both_import_and_scan() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("root/source");
        fs::create_dir_all(&source).unwrap();
        let template = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/image-inspector/ct-plugin.json");
        std::os::unix::fs::symlink(template, source.join(MANIFEST_FILE_NAME)).unwrap();
        assert!(matches!(
            import_local_plugin(&source, &dir.path().join("installed")),
            Err(RegistryError::SymlinkNotAllowed(_))
        ));
        let scan = PluginRegistry::scan(None, source.parent().unwrap(), &PluginsState::default());
        assert!(scan.plugins.is_empty());
        assert_eq!(scan.load_errors.len(), 1);
    }
}
