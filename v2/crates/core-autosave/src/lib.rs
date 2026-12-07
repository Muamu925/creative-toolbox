pub mod idle_engine;

use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use thiserror::Error;

pub const MAX_INDEX_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_DOCUMENTS: usize = 100;

#[derive(Debug, Error)]
pub enum AutosaveError {
    #[error("状态存储错误：{0}")]
    State(#[from] core_plugin::StateError),
    #[error("文档路径无效：{0}")]
    InvalidPath(String),
    #[error("当前文件与待核验的保存记录不符，请刷新状态后重开文档")]
    StaleEvidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteStatus {
    Seen,
    Requested,
    Updated,
    Unconfirmed,
}

impl WriteStatus {
    pub fn evidence_level(self) -> u8 {
        match self {
            Self::Seen => 0,
            Self::Requested => 1,
            Self::Unconfirmed => 1,
            Self::Updated => 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawIndex {
    schema: u32,
    documents: Vec<RawDocumentEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDocumentEntry {
    path: String,
    status: WriteStatus,
    file_modified_at: Option<f64>,
    requested_at: Option<f64>,
    written_path: Option<String>,
    recorded_at: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VerificationRecord {
    pub verified_at: String,
    pub verified_file_mtime: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AutosaveVerificationState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub verifications: BTreeMap<String, VerificationRecord>,
}

fn default_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutosaveDocumentView {
    pub path: String,
    pub file_name: String,
    pub host_app: String,
    pub status: WriteStatus,
    /// 0 = 仅观测到文档, 1 = 已发保存请求/待确认, 2 = 观测到磁盘更新, 3 = 已人工重开核验
    pub evidence_level: u8,
    pub file_modified_at: Option<f64>,
    pub requested_at: Option<f64>,
    pub written_path: Option<String>,
    pub recorded_at: f64,
    pub disk_exists: bool,
    pub disk_size_bytes: Option<u64>,
    pub disk_modified_at: Option<f64>,
    pub reopen_verified: bool,
    pub reopen_verified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutosaveSummary {
    pub total: usize,
    pub updated: usize,
    pub unconfirmed: usize,
    pub requested: usize,
    pub seen: usize,
    pub reopen_verified: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveGuardConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_guard_enabled")]
    pub enabled: bool,
    #[serde(default = "default_guard_interval")]
    pub interval_minutes: u32,
    #[serde(default = "default_guard_only_saved")]
    pub only_saved_documents: bool,
    #[serde(default)]
    pub updated_by: Option<String>,
    #[serde(default)]
    pub updated_at: Option<i64>,
}

fn default_guard_enabled() -> bool {
    true
}

fn default_guard_interval() -> u32 {
    5
}

fn default_guard_only_saved() -> bool {
    true
}

impl Default for AutosaveGuardConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            enabled: true,
            interval_minutes: 5,
            only_saved_documents: true,
            updated_by: Some("desktop".to_string()),
            updated_at: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosavePluginHeartbeat {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_guard_interval")]
    pub interval_minutes: u32,
    #[serde(default = "default_guard_only_saved")]
    pub only_saved_documents: bool,
    #[serde(default)]
    pub last_tick_ts: i64,
    #[serde(default)]
    pub last_save_ts: i64,
    #[serde(default)]
    pub last_saved_file: String,
    #[serde(default)]
    pub last_status: String,
    #[serde(default)]
    pub save_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutosaveSnapshot {
    pub index_path: String,
    pub index_exists: bool,
    pub warning: Option<String>,
    pub checked_at: String,
    pub summary: AutosaveSummary,
    pub documents: Vec<AutosaveDocumentView>,
    #[serde(default)]
    pub guard_config: AutosaveGuardConfig,
    #[serde(default)]
    pub plugin_heartbeat: Option<AutosavePluginHeartbeat>,
}

pub fn default_index_path() -> PathBuf {
    if let Ok(override_path) = std::env::var("CT_AUTOSAVE_INDEX_PATH") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs::home_dir() {
            return home
                .join("Library")
                .join("Application Support")
                .join("AutosaveLite")
                .join("DocumentHistory")
                .join("index.json");
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(data) = dirs::data_dir() {
            return data
                .join("AutosaveLite")
                .join("DocumentHistory")
                .join("index.json");
        }
    }

    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AutosaveLite")
        .join("DocumentHistory")
        .join("index.json")
}

pub fn load_verification_state(
    data_dir: &Path,
) -> Result<(AutosaveVerificationState, Option<PathBuf>), AutosaveError> {
    let path = data_dir.join("autosave-verifications.json");
    Ok(load_or_recover(&path)?)
}

pub fn save_verification_state(
    data_dir: &Path,
    state: &AutosaveVerificationState,
) -> Result<(), AutosaveError> {
    let path = data_dir.join("autosave-verifications.json");
    Ok(save_state(&path, state)?)
}

pub fn guard_config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("bridges").join("autosave-config.json")
}

pub fn plugin_heartbeat_path(data_dir: &Path) -> PathBuf {
    data_dir.join("bridges").join("aip-autosave-heartbeat.json")
}

pub fn idle_document_history_path(data_dir: &Path) -> PathBuf {
    data_dir.join("bridges").join("idle-document-history.json")
}

/// Persists an idle-autosave write attempt (`Requested` -> `Updated` / `Unconfirmed`)
/// into `bridges/idle-document-history.json` so native idle saves participate in the
/// same L1/L2/L3 evidence ledger as Autosave Lite and the Illustrator `.aip` bridge.
pub fn record_idle_document_event(
    data_dir: &Path,
    doc_path: &str,
    status: WriteStatus,
    requested_at: f64,
    file_modified_at: Option<f64>,
) -> Result<(), AutosaveError> {
    let trimmed = doc_path.trim();
    if trimmed.is_empty() {
        return Err(AutosaveError::InvalidPath("文档路径不能为空".to_string()));
    }
    let path = idle_document_history_path(data_dir);
    let mut index = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice::<RawIndex>(&bytes).unwrap_or(RawIndex {
            schema: 1,
            documents: Vec::new(),
        }),
        Err(_) => RawIndex {
            schema: 1,
            documents: Vec::new(),
        },
    };
    let now_ts = chrono::Utc::now().timestamp_millis() as f64 / 1000.0;
    let entry = RawDocumentEntry {
        path: trimmed.to_string(),
        status,
        file_modified_at,
        requested_at: Some(requested_at),
        written_path: Some(trimmed.to_string()),
        recorded_at: now_ts,
    };
    index.documents.retain(|d| d.path != trimmed);
    index.documents.insert(0, entry);
    if index.documents.len() > MAX_DOCUMENTS {
        index.documents.truncate(MAX_DOCUMENTS);
    }
    index.schema = 1;
    save_state(&path, &index)?;
    Ok(())
}

/// Merges idle-autosave recorded documents from `bridges/idle-document-history.json`
/// into a snapshot, preserving newer entries and recomputing summary counts.
pub fn merge_idle_document_history(
    snapshot: &mut AutosaveSnapshot,
    data_dir: &Path,
    verifications: &AutosaveVerificationState,
) {
    let idle_index_path = idle_document_history_path(data_dir);
    if !idle_index_path.is_file() {
        return;
    }
    let idle_snap = inspect_autosave_index(&idle_index_path, verifications);
    if idle_snap.documents.is_empty() {
        return;
    }
    snapshot.index_exists = true;
    for idle_doc in idle_snap.documents {
        if let Some(existing) = snapshot
            .documents
            .iter_mut()
            .find(|d| d.path == idle_doc.path)
        {
            if idle_doc.recorded_at > existing.recorded_at {
                *existing = idle_doc;
            }
        } else {
            snapshot.documents.push(idle_doc);
        }
    }
    snapshot.documents.sort_by(|a, b| {
        b.recorded_at
            .partial_cmp(&a.recorded_at)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if snapshot.documents.len() > MAX_DOCUMENTS {
        snapshot.documents.truncate(MAX_DOCUMENTS);
    }
    let mut summary = AutosaveSummary {
        total: snapshot.documents.len(),
        updated: 0,
        unconfirmed: 0,
        requested: 0,
        seen: 0,
        reopen_verified: 0,
    };
    for doc in &snapshot.documents {
        match doc.status {
            WriteStatus::Updated => summary.updated += 1,
            WriteStatus::Unconfirmed => summary.unconfirmed += 1,
            WriteStatus::Requested => summary.requested += 1,
            WriteStatus::Seen => summary.seen += 1,
        }
        if doc.reopen_verified {
            summary.reopen_verified += 1;
        }
    }
    snapshot.summary = summary;
}

pub fn load_guard_config(data_dir: &Path) -> AutosaveGuardConfig {
    let path = guard_config_path(data_dir);
    fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<AutosaveGuardConfig>(&bytes).ok())
        .map(|mut cfg| {
            cfg.interval_minutes = cfg.interval_minutes.clamp(1, 120);
            cfg
        })
        .unwrap_or_default()
}

pub fn save_guard_config(
    data_dir: &Path,
    enabled: bool,
    interval_minutes: u32,
    only_saved_documents: bool,
) -> Result<AutosaveGuardConfig, AutosaveError> {
    let cfg = AutosaveGuardConfig {
        schema_version: 1,
        enabled,
        interval_minutes: interval_minutes.clamp(1, 120),
        only_saved_documents,
        updated_by: Some("desktop".to_string()),
        updated_at: Some(chrono::Utc::now().timestamp()),
    };
    let path = guard_config_path(data_dir);
    save_state(&path, &cfg)?;
    Ok(cfg)
}

pub fn read_plugin_heartbeat(data_dir: &Path) -> Option<AutosavePluginHeartbeat> {
    let path = plugin_heartbeat_path(data_dir);
    fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<AutosavePluginHeartbeat>(&bytes).ok())
}

pub fn attach_bridge_state(snapshot: &mut AutosaveSnapshot, data_dir: &Path) {
    snapshot.guard_config = load_guard_config(data_dir);
    snapshot.plugin_heartbeat = read_plugin_heartbeat(data_dir);
}

pub fn mark_reopen_verified(
    state: &mut AutosaveVerificationState,
    index_path: &Path,
    doc_path: &str,
    observed_mtime: Option<f64>,
    verified: bool,
) -> Result<(), AutosaveError> {
    mark_reopen_verified_with_bridge(state, index_path, None, doc_path, observed_mtime, verified)
}

pub fn mark_reopen_verified_with_bridge(
    state: &mut AutosaveVerificationState,
    index_path: &Path,
    data_dir: Option<&Path>,
    doc_path: &str,
    observed_mtime: Option<f64>,
    verified: bool,
) -> Result<(), AutosaveError> {
    let trimmed = doc_path.trim();
    if trimmed.is_empty() {
        return Err(AutosaveError::InvalidPath("路径不能为空".to_string()));
    }
    if verified {
        let mut snapshot = inspect_autosave_index(index_path, state);
        if let Some(dir) = data_dir {
            merge_idle_document_history(&mut snapshot, dir, state);
        }
        let valid = snapshot.documents.iter().any(|doc| {
            doc.path == trimmed
                && doc.status == WriteStatus::Updated
                && doc.disk_exists
                && mtimes_match(doc.disk_modified_at, observed_mtime)
        });
        if !valid {
            return Err(AutosaveError::StaleEvidence);
        }
        state.verifications.insert(
            trimmed.to_string(),
            VerificationRecord {
                verified_at: chrono::Utc::now().to_rfc3339(),
                verified_file_mtime: observed_mtime,
            },
        );
    } else {
        state.verifications.remove(trimmed);
    }
    Ok(())
}

fn detect_host_app(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "ai" | "ait" | "eps" => "Adobe Illustrator",
        "psd" | "psb" | "psdt" => "Adobe Photoshop",
        "toe" | "tox" => "TouchDesigner",
        "aep" => "After Effects",
        "prproj" => "Premiere Pro",
        "indd" => "InDesign",
        "sketch" => "Sketch",
        "fig" => "Figma",
        "blend" => "Blender",
        "c4d" => "Cinema 4D",
        _ => "设计文档",
    }
}

fn read_disk_stats(path: &str) -> (bool, Option<u64>, Option<f64>) {
    match fs::metadata(path) {
        Ok(meta) if meta.is_file() => {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64());
            (true, Some(meta.len()), mtime)
        }
        _ => (false, None, None),
    }
}

fn mtimes_match(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => (x - y).abs() <= 0.000001,
        _ => false,
    }
}

/// Read-only inspection of the Autosave Lite history index.
/// Never modifies the Autosave Lite index file or any user document.
pub fn inspect_autosave_index(
    index_path: &Path,
    verifications: &AutosaveVerificationState,
) -> AutosaveSnapshot {
    let checked_at = chrono::Utc::now().to_rfc3339();
    let empty_summary = AutosaveSummary {
        total: 0,
        updated: 0,
        unconfirmed: 0,
        requested: 0,
        seen: 0,
        reopen_verified: 0,
    };

    let meta = match fs::metadata(index_path) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return AutosaveSnapshot {
                index_path: index_path.display().to_string(),
                index_exists: false,
                warning: None,
                checked_at,
                summary: empty_summary,
                documents: Vec::new(),
                guard_config: AutosaveGuardConfig::default(),
                plugin_heartbeat: None,
            };
        }
        Err(err) => {
            return AutosaveSnapshot {
                index_path: index_path.display().to_string(),
                index_exists: false,
                warning: Some(format!("无法读取保存历史文件：{err}")),
                checked_at,
                summary: empty_summary,
                documents: Vec::new(),
                guard_config: AutosaveGuardConfig::default(),
                plugin_heartbeat: None,
            };
        }
    };

    if meta.len() > MAX_INDEX_BYTES {
        return AutosaveSnapshot {
            index_path: index_path.display().to_string(),
            index_exists: true,
            warning: Some("保存历史文件超过 2 MiB 上限，已跳过读取。".to_string()),
            checked_at,
            summary: empty_summary,
            documents: Vec::new(),
            guard_config: AutosaveGuardConfig::default(),
            plugin_heartbeat: None,
        };
    }

    let bytes = match fs::read(index_path) {
        Ok(b) => b,
        Err(err) => {
            return AutosaveSnapshot {
                index_path: index_path.display().to_string(),
                index_exists: true,
                warning: Some(format!("读取保存历史失败：{err}")),
                checked_at,
                summary: empty_summary,
                documents: Vec::new(),
                guard_config: AutosaveGuardConfig::default(),
                plugin_heartbeat: None,
            };
        }
    };

    let parsed: RawIndex = match serde_json::from_slice(&bytes) {
        Ok(idx) => idx,
        Err(_) => {
            return AutosaveSnapshot {
                index_path: index_path.display().to_string(),
                index_exists: true,
                warning: Some("保存历史 JSON 格式异常，请检查 Autosave Lite 状态。".to_string()),
                checked_at,
                summary: empty_summary,
                documents: Vec::new(),
                guard_config: AutosaveGuardConfig::default(),
                plugin_heartbeat: None,
            };
        }
    };

    if parsed.schema != 1 {
        return AutosaveSnapshot {
            index_path: index_path.display().to_string(),
            index_exists: true,
            warning: Some(format!("不支持的保存历史协议版本：v{}", parsed.schema)),
            checked_at,
            summary: empty_summary,
            documents: Vec::new(),
            guard_config: AutosaveGuardConfig::default(),
            plugin_heartbeat: None,
        };
    }

    let mut documents = Vec::new();
    for raw in parsed.documents.into_iter().take(MAX_DOCUMENTS) {
        let target_check_path = raw.written_path.as_deref().unwrap_or(&raw.path);
        let (disk_exists, disk_size_bytes, disk_modified_at) = read_disk_stats(target_check_path);

        let verification = verifications.verifications.get(&raw.path);
        let (reopen_verified, reopen_verified_at) = match verification {
            Some(rec)
                if raw.status == WriteStatus::Updated
                    && disk_exists
                    && mtimes_match(rec.verified_file_mtime, disk_modified_at) =>
            {
                (true, Some(rec.verified_at.clone()))
            }
            _ => (false, None),
        };

        let evidence_level = if reopen_verified {
            3
        } else {
            raw.status.evidence_level()
        };

        let file_name = Path::new(&raw.path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&raw.path)
            .to_string();

        documents.push(AutosaveDocumentView {
            host_app: detect_host_app(&raw.path).to_string(),
            file_name,
            path: raw.path,
            status: raw.status,
            evidence_level,
            file_modified_at: raw.file_modified_at,
            requested_at: raw.requested_at,
            written_path: raw.written_path,
            recorded_at: raw.recorded_at,
            disk_exists,
            disk_size_bytes,
            disk_modified_at,
            reopen_verified,
            reopen_verified_at,
        });
    }

    // Most recently recorded first
    documents.sort_by(|a, b| {
        b.recorded_at
            .partial_cmp(&a.recorded_at)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut summary = empty_summary;
    summary.total = documents.len();
    for doc in &documents {
        match doc.status {
            WriteStatus::Updated => summary.updated += 1,
            WriteStatus::Unconfirmed => summary.unconfirmed += 1,
            WriteStatus::Requested => summary.requested += 1,
            WriteStatus::Seen => summary.seen += 1,
        }
        if doc.reopen_verified {
            summary.reopen_verified += 1;
        }
    }

    AutosaveSnapshot {
        index_path: index_path.display().to_string(),
        index_exists: true,
        warning: None,
        checked_at,
        summary,
        documents,
        guard_config: AutosaveGuardConfig::default(),
        plugin_heartbeat: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn guard_config_and_plugin_heartbeat_roundtrip() {
        let dir = tempdir().unwrap();
        let saved = save_guard_config(dir.path(), false, 10, true).unwrap();
        assert!(!saved.enabled);
        assert_eq!(saved.interval_minutes, 10);
        let reloaded = load_guard_config(dir.path());
        assert!(!reloaded.enabled);
        assert_eq!(reloaded.interval_minutes, 10);

        let hb_path = plugin_heartbeat_path(dir.path());
        fs::create_dir_all(hb_path.parent().unwrap()).unwrap();
        fs::write(
            &hb_path,
            r#"{"enabled":false,"interval_minutes":10,"only_saved_documents":true,"last_tick_ts":1765080000,"last_save_ts":1765079900,"last_saved_file":"/tmp/a.ai","last_status":"updated","save_count":3}"#,
        )
        .unwrap();
        let hb = read_plugin_heartbeat(dir.path()).unwrap();
        assert_eq!(hb.save_count, 3);
        assert_eq!(hb.last_status, "updated");
    }

    #[test]
    fn missing_index_returns_clean_empty_snapshot() {
        let dir = tempdir().unwrap();
        let snap = inspect_autosave_index(
            &dir.path().join("missing.json"),
            &AutosaveVerificationState::default(),
        );
        assert!(!snap.index_exists);
        assert!(snap.warning.is_none());
        assert_eq!(snap.summary.total, 0);
    }

    #[test]
    fn enforces_three_level_evidence_and_invalidates_reopen_on_mtime_change() {
        let dir = tempdir().unwrap();
        let doc_file = dir.path().join("poster.ai");
        fs::write(&doc_file, b"%!PS-Adobe-3.0").unwrap();
        let (_, _, disk_mtime) = read_disk_stats(doc_file.to_str().unwrap());

        let index_path = dir.path().join("index.json");
        let payload = serde_json::json!({
            "schema": 1,
            "documents": [
                {
                    "path": doc_file.to_str().unwrap(),
                    "status": "updated",
                    "fileModifiedAt": disk_mtime,
                    "requestedAt": 1733500000.0,
                    "writtenPath": doc_file.to_str().unwrap(),
                    "recordedAt": 1733500010.0
                },
                {
                    "path": "/tmp/nonexistent-banner.psd",
                    "status": "unconfirmed",
                    "fileModifiedAt": 1733499000.0,
                    "requestedAt": 1733500005.0,
                    "writtenPath": null,
                    "recordedAt": 1733500030.0
                }
            ]
        });
        fs::write(&index_path, serde_json::to_vec(&payload).unwrap()).unwrap();

        let mut verifications = AutosaveVerificationState::default();
        let snap1 = inspect_autosave_index(&index_path, &verifications);
        assert!(snap1.index_exists);
        assert_eq!(snap1.summary.total, 2);
        assert_eq!(snap1.summary.updated, 1);
        assert_eq!(snap1.summary.unconfirmed, 1);
        assert_eq!(snap1.summary.reopen_verified, 0);

        // Most recent (unconfirmed) first
        assert_eq!(snap1.documents[0].status, WriteStatus::Unconfirmed);
        assert_eq!(snap1.documents[0].evidence_level, 1);
        assert_eq!(snap1.documents[0].host_app, "Adobe Photoshop");

        // Updated document is level 2 until explicitly reopen-verified
        assert_eq!(snap1.documents[1].status, WriteStatus::Updated);
        assert_eq!(snap1.documents[1].evidence_level, 2);
        assert!(snap1.documents[1].disk_exists);

        // Mark reopen-verified with matching mtime -> rises to level 3
        mark_reopen_verified(
            &mut verifications,
            &index_path,
            doc_file.to_str().unwrap(),
            disk_mtime,
            true,
        )
        .unwrap();
        let snap2 = inspect_autosave_index(&index_path, &verifications);
        assert_eq!(snap2.summary.reopen_verified, 1);
        assert_eq!(snap2.documents[1].evidence_level, 3);
        assert!(snap2.documents[1].reopen_verified);

        fs::remove_file(&doc_file).unwrap();
        let missing = inspect_autosave_index(&index_path, &verifications);
        assert_eq!(missing.documents[1].evidence_level, 2);
        assert!(!missing.documents[1].disk_exists);
        assert!(matches!(
            mark_reopen_verified(
                &mut verifications,
                &index_path,
                doc_file.to_str().unwrap(),
                disk_mtime,
                true,
            ),
            Err(AutosaveError::StaleEvidence)
        ));
        fs::write(&doc_file, b"new revision").unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&doc_file)
            .unwrap()
            .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1733500200))
            .unwrap();
        let rewritten = inspect_autosave_index(&index_path, &verifications);
        assert_eq!(rewritten.summary.reopen_verified, 0);
        assert_eq!(rewritten.documents[1].evidence_level, 2);

        let unchanged = verifications.clone();
        assert!(matches!(
            mark_reopen_verified(
                &mut verifications,
                &index_path,
                doc_file.to_str().unwrap(),
                disk_mtime,
                true,
            ),
            Err(AutosaveError::StaleEvidence)
        ));
        assert_eq!(unchanged, verifications);
        // Revocation still works if the history provider or document is unavailable.
        fs::remove_file(&index_path).unwrap();
        mark_reopen_verified(
            &mut verifications,
            &index_path,
            doc_file.to_str().unwrap(),
            None,
            false,
        )
        .unwrap();
        assert!(verifications.verifications.is_empty());
    }

    #[test]
    fn corrupt_index_reports_warning_without_modifying_file() {
        let dir = tempdir().unwrap();
        let index_path = dir.path().join("index.json");
        fs::write(&index_path, b"{not valid json").unwrap();
        let snap = inspect_autosave_index(&index_path, &AutosaveVerificationState::default());
        assert!(snap.index_exists);
        assert!(snap.warning.is_some());
        assert_eq!(fs::read(&index_path).unwrap(), b"{not valid json");
    }

    #[test]
    fn merges_idle_document_history_and_enforces_strict_mtime_reopen_verification() {
        let dir = tempdir().unwrap();
        let doc = dir.path().join("Poster_v2.psd");
        fs::write(&doc, b"psd-v1").unwrap();
        let missing_lite_index = dir.path().join("missing-index.json");
        let mut verifications = AutosaveVerificationState::default();

        // L1 Requested entry cannot be reopen-verified
        record_idle_document_event(
            dir.path(),
            doc.to_str().unwrap(),
            WriteStatus::Requested,
            1765080000.0,
            None,
        )
        .unwrap();
        let mut snap = inspect_autosave_index(&missing_lite_index, &verifications);
        merge_idle_document_history(&mut snap, dir.path(), &verifications);
        assert_eq!(snap.summary.total, 1);
        assert_eq!(snap.summary.requested, 1);
        assert_eq!(snap.documents[0].evidence_level, 1);

        let disk_mtime = snap.documents[0].disk_modified_at;
        assert!(matches!(
            mark_reopen_verified_with_bridge(
                &mut verifications,
                &missing_lite_index,
                Some(dir.path()),
                doc.to_str().unwrap(),
                disk_mtime,
                true,
            ),
            Err(AutosaveError::StaleEvidence)
        ));

        // Promote to L2 Updated -> now strictly verifiable with exact disk_mtime
        record_idle_document_event(
            dir.path(),
            doc.to_str().unwrap(),
            WriteStatus::Updated,
            1765080000.0,
            disk_mtime,
        )
        .unwrap();
        mark_reopen_verified_with_bridge(
            &mut verifications,
            &missing_lite_index,
            Some(dir.path()),
            doc.to_str().unwrap(),
            disk_mtime,
            true,
        )
        .unwrap();
        let mut verified_snap = inspect_autosave_index(&missing_lite_index, &verifications);
        merge_idle_document_history(&mut verified_snap, dir.path(), &verifications);
        assert_eq!(verified_snap.summary.updated, 1);
        assert_eq!(verified_snap.summary.reopen_verified, 1);
        assert_eq!(verified_snap.documents[0].evidence_level, 3);
    }
}
