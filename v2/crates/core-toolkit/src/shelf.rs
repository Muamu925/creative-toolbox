use crate::ToolkitError;
use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const FILE_SHELF_STATE: &str = "toolkit-file-shelf.json";
const MAX_SHELF_ITEMS: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredShelfItem {
    pub path: String,
    pub note: Option<String>,
    pub pinned: bool,
    pub added_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileShelfState {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub items: Vec<StoredShelfItem>,
}

fn default_schema() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShelfItemView {
    pub path: String,
    pub file_name: String,
    pub extension: String,
    pub size_bytes: Option<u64>,
    pub exists: bool,
    pub is_dir: bool,
    pub note: Option<String>,
    pub pinned: bool,
    pub added_at: String,
}

pub fn load_shelf_state(
    data_dir: &Path,
) -> Result<(FileShelfState, Option<PathBuf>), ToolkitError> {
    let (state, backup) = load_or_recover::<FileShelfState>(&data_dir.join(FILE_SHELF_STATE))?;
    Ok((state, backup))
}

pub fn save_shelf_state(data_dir: &Path, state: &FileShelfState) -> Result<(), ToolkitError> {
    save_state(&data_dir.join(FILE_SHELF_STATE), state)?;
    Ok(())
}

pub fn add_shelf_paths(state: &mut FileShelfState, paths: &[String]) -> usize {
    let now = chrono::Utc::now().to_rfc3339();
    let mut added = 0usize;
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let p = Path::new(trimmed);
        if !p.exists() {
            continue;
        }
        let normalized = p
            .canonicalize()
            .unwrap_or_else(|_| p.to_path_buf())
            .display()
            .to_string();
        let prev = state.items.iter().find(|i| i.path == normalized).cloned();
        state.items.retain(|i| i.path != normalized);
        state.items.insert(
            0,
            StoredShelfItem {
                path: normalized,
                note: prev.as_ref().and_then(|x| x.note.clone()),
                pinned: prev.as_ref().map(|x| x.pinned).unwrap_or(false),
                added_at: now.clone(),
            },
        );
        added += 1;
    }
    state.items.truncate(MAX_SHELF_ITEMS);
    added
}

pub fn build_shelf_views(state: &FileShelfState) -> Vec<ShelfItemView> {
    let mut views: Vec<ShelfItemView> = state
        .items
        .iter()
        .map(|item| {
            let p = Path::new(&item.path);
            let meta = fs::metadata(p).ok();
            let exists = meta.is_some();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size_bytes = meta.as_ref().filter(|m| m.is_file()).map(|m| m.len());
            let file_name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&item.path)
                .to_string();
            let extension = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            ShelfItemView {
                path: item.path.clone(),
                file_name,
                extension,
                size_bytes,
                exists,
                is_dir,
                note: item.note.clone(),
                pinned: item.pinned,
                added_at: item.added_at.clone(),
            }
        })
        .collect();
    views.sort_by_key(|v| !v.pinned);
    views
}
