use crate::manifest::PluginManifest;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const DATA_DIR_ENV: &str = "CT_V2_DATA_DIR";
pub const STATE_FILE_NAME: &str = "plugins-state.json";

#[derive(Debug, Error)]
pub enum StateError {
    #[error("读写插件状态文件失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("解析插件状态文件失败：{0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginEntryState {
    pub enabled: Option<bool>,
    #[serde(default)]
    pub config: Map<String, Value>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginsState {
    #[serde(default)]
    pub plugins: BTreeMap<String, PluginEntryState>,
}

pub fn resolve_data_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var(DATA_DIR_ENV) {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CreativeToolboxV2")
}

impl PluginsState {
    pub fn load(data_dir: &Path) -> Result<Self, StateError> {
        crate::storage::read_state(&data_dir.join(STATE_FILE_NAME))
    }

    pub fn save_atomic(&self, data_dir: &Path) -> Result<(), StateError> {
        crate::storage::save_state(&data_dir.join(STATE_FILE_NAME), self)
    }

    pub fn set_enabled(&mut self, plugin_id: &str, enabled: bool) {
        let entry = self.plugins.entry(plugin_id.to_string()).or_default();
        entry.enabled = Some(enabled);
        entry.updated_at = Some(Utc::now().to_rfc3339());
    }

    pub fn set_config(&mut self, plugin_id: &str, config: Map<String, Value>) {
        let entry = self.plugins.entry(plugin_id.to_string()).or_default();
        entry.config = config;
        entry.updated_at = Some(Utc::now().to_rfc3339());
    }

    pub fn is_enabled(&self, manifest: &PluginManifest) -> bool {
        self.plugins
            .get(&manifest.id)
            .and_then(|e| e.enabled)
            .unwrap_or(manifest.default_enabled)
    }
}

pub fn effective_config(manifest: &PluginManifest, state: &PluginsState) -> Map<String, Value> {
    let mut merged = Map::new();
    for field in &manifest.config_schema {
        if let Some(default_val) = &field.default {
            merged.insert(field.key.clone(), default_val.clone());
        }
    }
    if let Some(entry) = state.plugins.get(&manifest.id) {
        for (k, v) in &entry.config {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn atomic_save_and_reload_plugins_state() {
        let dir = tempdir().unwrap();
        let mut state = PluginsState::default();
        state.set_enabled("vtracer-svg", false);
        let mut cfg = Map::new();
        cfg.insert(
            "color_mode".to_string(),
            Value::String("binary".to_string()),
        );
        state.set_config("vtracer-svg", cfg);

        state.save_atomic(dir.path()).unwrap();
        let reloaded = PluginsState::load(dir.path()).unwrap();
        assert_eq!(reloaded.plugins["vtracer-svg"].enabled, Some(false));
        assert_eq!(
            reloaded.plugins["vtracer-svg"].config.get("color_mode"),
            Some(&Value::String("binary".to_string()))
        );
    }
}
