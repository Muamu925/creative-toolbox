pub mod activation;
pub mod sfnt;

use activation::{ActivationError, TempActivationManager};
use core_plugin::storage::{is_link, load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use walkdir::WalkDir;

const MAX_SYSTEM_FONTS: usize = 400;
const MAX_LOCAL_FOLDER_FONTS: usize = 600;
const MAX_SCAN_DEPTH: usize = 4;

#[derive(Debug, Error)]
pub enum FontShelfError {
    #[error("状态存储错误：{0}")]
    State(#[from] core_plugin::StateError),
    #[error("临时激活错误：{0}")]
    Activation(#[from] ActivationError),
    #[error("无效的字体目录：{0}")]
    InvalidFolder(String),
    #[error("无效的分组名称：{0}")]
    InvalidGroup(String),
    #[error("未找到指定字体：{0}")]
    FontNotFound(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FontLicenseTag {
    FreeCommercial,
    CommercialOwned,
    PersonalOnly,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontSource {
    System,
    LocalFolder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontGroup {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontMetadataOverride {
    #[serde(default)]
    pub license_tag: FontLicenseTag,
    #[serde(default)]
    pub group_ids: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontShelfState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub local_folders: Vec<String>,
    #[serde(default = "default_groups")]
    pub groups: Vec<FontGroup>,
    #[serde(default)]
    pub overrides: BTreeMap<String, FontMetadataOverride>,
}

fn default_schema_version() -> u32 {
    1
}

fn default_groups() -> Vec<FontGroup> {
    vec![
        FontGroup {
            id: "commercial".to_string(),
            name: "商用常用".to_string(),
        },
        FontGroup {
            id: "display".to_string(),
            name: "标题展示".to_string(),
        },
        FontGroup {
            id: "body".to_string(),
            name: "正文排版".to_string(),
        },
    ]
}

impl Default for FontShelfState {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            local_folders: Vec::new(),
            groups: default_groups(),
            overrides: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontAssetView {
    pub id: String,
    pub family: String,
    pub style: String,
    pub postscript_name: String,
    pub weight: u16,
    pub glyph_count: Option<u16>,
    pub path: String,
    pub source: FontSource,
    pub activated: bool,
    pub license_tag: FontLicenseTag,
    pub group_ids: Vec<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontShelfSnapshot {
    pub local_folders: Vec<String>,
    pub groups: Vec<FontGroup>,
    pub fonts: Vec<FontAssetView>,
    pub active_temp_count: usize,
    pub glyph_index_path: String,
    pub glyph_index_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlyphIndexEntry {
    pub font_id: String,
    pub family: String,
    pub style: String,
    pub postscript_name: String,
    pub weight: u16,
    pub path: String,
    pub source: FontSource,
    pub activated: bool,
    pub license_tag: FontLicenseTag,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlyphIndexDocument {
    pub schema_version: u32,
    pub generated_at: String,
    pub fonts: Vec<GlyphIndexEntry>,
}

pub fn load_state(data_dir: &Path) -> Result<(FontShelfState, Option<PathBuf>), FontShelfError> {
    let path = data_dir.join("fonts-state.json");
    let (mut state, backup) = load_or_recover::<FontShelfState>(&path)?;
    if state.groups.is_empty() {
        state.groups = default_groups();
    }
    Ok((state, backup))
}

pub fn persist_state(data_dir: &Path, state: &FontShelfState) -> Result<(), FontShelfError> {
    let path = data_dir.join("fonts-state.json");
    Ok(save_state(&path, state)?)
}

pub fn glyph_index_path(data_dir: &Path) -> PathBuf {
    data_dir.join("bridges").join("font-glyph-index.json")
}

pub fn add_local_folder(
    state: &mut FontShelfState,
    folder: &Path,
) -> Result<String, FontShelfError> {
    let meta = fs::symlink_metadata(folder)
        .map_err(|_| FontShelfError::InvalidFolder(folder.display().to_string()))?;
    if !meta.is_dir() || is_link(&meta) {
        return Err(FontShelfError::InvalidFolder(
            "请选择真实存在的普通文件夹（不支持符号链接）".to_string(),
        ));
    }
    let canonical = fs::canonicalize(folder)
        .map_err(|_| FontShelfError::InvalidFolder(folder.display().to_string()))?;
    let key = canonical.display().to_string();
    if !state.local_folders.contains(&key) {
        state.local_folders.push(key.clone());
    }
    Ok(key)
}

pub fn remove_local_folder(state: &mut FontShelfState, folder: &str) -> bool {
    let before = state.local_folders.len();
    state.local_folders.retain(|f| f != folder);
    state.local_folders.len() != before
}

pub fn create_group(state: &mut FontShelfState, name: &str) -> Result<FontGroup, FontShelfError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 32 {
        return Err(FontShelfError::InvalidGroup(
            "分组名称长度须在 1 至 32 个字符之间".to_string(),
        ));
    }
    let slug_hash = compute_stable_id(&format!("group:{trimmed}"));
    let id = format!("grp-{}", &slug_hash[..8]);
    if let Some(existing) = state.groups.iter().find(|g| g.name == trimmed) {
        return Ok(existing.clone());
    }
    let group = FontGroup {
        id,
        name: trimmed.to_string(),
    };
    state.groups.push(group.clone());
    Ok(group)
}

pub fn update_font_metadata(
    state: &mut FontShelfState,
    font_id: &str,
    license_tag: FontLicenseTag,
    group_ids: Vec<String>,
    notes: Option<String>,
) {
    let valid_groups: BTreeSet<&str> = state.groups.iter().map(|g| g.id.as_str()).collect();
    let filtered_groups: Vec<String> = group_ids
        .into_iter()
        .filter(|id| valid_groups.contains(id.as_str()))
        .collect();
    state.overrides.insert(
        font_id.to_string(),
        FontMetadataOverride {
            license_tag,
            group_ids: filtered_groups,
            notes: notes.and_then(|n| {
                let t = n.trim().to_string();
                if t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            }),
        },
    );
}

fn is_supported_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| matches!(s.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc"))
        .unwrap_or(false)
}

fn compute_stable_id(key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    let digest = hex::encode(hasher.finalize());
    digest[..16].to_string()
}

fn system_font_directories() -> Vec<PathBuf> {
    let mut dirs_list = Vec::new();
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs::home_dir() {
            dirs_list.push(home.join("Library").join("Fonts"));
        }
        dirs_list.push(PathBuf::from("/Library/Fonts"));
        dirs_list.push(PathBuf::from("/System/Library/Fonts"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = dirs::data_local_dir() {
            dirs_list.push(local.join("Microsoft").join("Windows").join("Fonts"));
        }
        if let Ok(windir) = std::env::var("WINDIR") {
            dirs_list.push(PathBuf::from(windir).join("Fonts"));
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(home) = dirs::home_dir() {
            dirs_list.push(home.join(".local/share/fonts"));
        }
        dirs_list.push(PathBuf::from("/usr/share/fonts"));
    }
    dirs_list
}

fn scan_directory(
    dir: &Path,
    source: FontSource,
    limit: usize,
    seen_paths: &mut BTreeSet<String>,
    out: &mut Vec<(PathBuf, FontSource)>,
) {
    if !dir.is_dir() {
        return;
    }
    for entry in WalkDir::new(dir)
        .max_depth(MAX_SCAN_DEPTH)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if out.len() >= limit {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if !is_supported_font_file(path) {
            continue;
        }
        let key = path.display().to_string();
        if seen_paths.insert(key) {
            out.push((path.to_path_buf(), source));
        }
    }
}

pub fn scan_font_shelf(
    data_dir: &Path,
    state: &FontShelfState,
    activations: &TempActivationManager,
    include_system_fonts: bool,
) -> FontShelfSnapshot {
    let mut seen_paths = BTreeSet::new();
    let mut raw_entries: Vec<(PathBuf, FontSource)> = Vec::new();

    for folder in &state.local_folders {
        scan_directory(
            Path::new(folder),
            FontSource::LocalFolder,
            MAX_LOCAL_FOLDER_FONTS,
            &mut seen_paths,
            &mut raw_entries,
        );
    }

    if include_system_fonts {
        let local_count = raw_entries.len();
        for sys_dir in system_font_directories() {
            scan_directory(
                &sys_dir,
                FontSource::System,
                local_count + MAX_SYSTEM_FONTS,
                &mut seen_paths,
                &mut raw_entries,
            );
        }
    }

    let mut fonts: Vec<FontAssetView> = raw_entries
        .into_iter()
        .map(|(path, source)| {
            let path_str = path.display().to_string();
            let id = compute_stable_id(&path_str);
            let parsed = sfnt::parse_font_file(&path);
            let ov = state.overrides.get(&id);
            let activated = match source {
                FontSource::System => true,
                FontSource::LocalFolder => activations.is_active(&id),
            };
            FontAssetView {
                id,
                family: parsed.family,
                style: parsed.style,
                postscript_name: parsed.postscript_name,
                weight: parsed.weight,
                glyph_count: parsed.glyph_count,
                path: path_str,
                source,
                activated,
                license_tag: ov.map(|o| o.license_tag).unwrap_or_default(),
                group_ids: ov.map(|o| o.group_ids.clone()).unwrap_or_default(),
                notes: ov.and_then(|o| o.notes.clone()),
            }
        })
        .collect();

    // Sort local folder fonts first, then alphabetically by family + weight
    fonts.sort_by(|a, b| {
        let sa = if a.source == FontSource::LocalFolder {
            0
        } else {
            1
        };
        let sb = if b.source == FontSource::LocalFolder {
            0
        } else {
            1
        };
        sa.cmp(&sb)
            .then_with(|| a.family.to_lowercase().cmp(&b.family.to_lowercase()))
            .then_with(|| a.weight.cmp(&b.weight))
    });

    let index_file = glyph_index_path(data_dir);
    FontShelfSnapshot {
        local_folders: state.local_folders.clone(),
        groups: state.groups.clone(),
        fonts,
        active_temp_count: activations.active_ids().len(),
        glyph_index_exists: index_file.is_file(),
        glyph_index_path: index_file.display().to_string(),
    }
}

/// Atomically exports the shared font & glyph index consumed by `CTTextRecovery.aip`.
pub fn export_glyph_index(
    data_dir: &Path,
    snapshot: &FontShelfSnapshot,
) -> Result<GlyphIndexDocument, FontShelfError> {
    let doc = GlyphIndexDocument {
        schema_version: 1,
        generated_at: chrono::Utc::now().to_rfc3339(),
        fonts: snapshot
            .fonts
            .iter()
            .map(|f| GlyphIndexEntry {
                font_id: f.id.clone(),
                family: f.family.clone(),
                style: f.style.clone(),
                postscript_name: f.postscript_name.clone(),
                weight: f.weight,
                path: f.path.clone(),
                source: f.source,
                activated: f.activated,
                license_tag: f.license_tag,
            })
            .collect(),
    };
    let target = glyph_index_path(data_dir);
    save_state(&target, &doc)?;
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn scans_local_folder_persists_metadata_and_exports_glyph_index() {
        let dir = tempdir().unwrap();
        let data_dir = dir.path().join("data");
        let fonts_dir = dir.path().join("uninstalled-fonts");
        fs::create_dir_all(&fonts_dir).unwrap();
        fs::write(fonts_dir.join("BrandSans-Bold.otf"), b"stub-otf").unwrap();
        fs::write(fonts_dir.join("Notes.txt"), b"ignored").unwrap();

        let (mut state, backup) = load_state(&data_dir).unwrap();
        assert!(backup.is_none());
        let added = add_local_folder(&mut state, &fonts_dir).unwrap();
        assert_eq!(state.local_folders, vec![added]);

        let grp = create_group(&mut state, "海报标题").unwrap();
        let activations = TempActivationManager::default();
        let snap1 = scan_font_shelf(&data_dir, &state, &activations, false);
        assert_eq!(snap1.fonts.len(), 1);
        assert_eq!(snap1.fonts[0].family, "BrandSans");
        assert_eq!(snap1.fonts[0].weight, 700);
        assert!(!snap1.fonts[0].activated);

        let font_id = snap1.fonts[0].id.clone();
        update_font_metadata(
            &mut state,
            &font_id,
            FontLicenseTag::FreeCommercial,
            vec![grp.id.clone()],
            Some("客户品牌指定".to_string()),
        );
        persist_state(&data_dir, &state).unwrap();

        let (reloaded, _) = load_state(&data_dir).unwrap();
        let snap2 = scan_font_shelf(&data_dir, &reloaded, &activations, false);
        assert_eq!(snap2.fonts[0].license_tag, FontLicenseTag::FreeCommercial);
        assert_eq!(snap2.fonts[0].group_ids, vec![grp.id]);

        let index = export_glyph_index(&data_dir, &snap2).unwrap();
        assert_eq!(index.schema_version, 1);
        assert_eq!(index.fonts.len(), 1);
        assert!(glyph_index_path(&data_dir).is_file());
    }

    #[test]
    fn corrupt_fonts_state_recovers_with_backup() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("fonts-state.json"), b"{bad").unwrap();
        let (state, backup) = load_state(dir.path()).unwrap();
        assert!(backup.is_some());
        assert!(!state.groups.is_empty());
    }
}
