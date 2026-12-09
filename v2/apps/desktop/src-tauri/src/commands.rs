use core_assistant::{
    apply_config_update as update_assistant_config_state, ask_assistant as query_assistant_llm,
    ask_assistant_stream as query_assistant_llm_stream, load_config as load_assistant_config,
    save_config as save_assistant_config_file, search_local_docs as search_assistant_knowledge,
    AssistantConfig, AssistantConfigUpdate, AssistantConfigView, AssistantError, AssistantReply,
    ChatMessage, DocSnippet, StreamChunkPayload,
};
use core_autosave::{
    attach_bridge_state as attach_autosave_bridge_state,
    default_index_path as autosave_default_index_path,
    idle_engine::{
        dispatch_save_shortcut, load_idle_config, load_idle_events,
        normalize_rule as normalize_idle_rule, probe_foreground_observation, save_idle_config,
        save_idle_events, IdleActivityEvent, IdleActivityKind, IdleAutosaveConfig, IdleGuardEngine,
        IdleGuardMode, IdleRule, IdleRuntimeSnapshot, TickDecision,
    },
    inspect_autosave_index, load_verification_state as load_autosave_verifications,
    mark_reopen_verified_with_bridge as set_autosave_reopen_verified_with_bridge,
    merge_idle_document_history, record_idle_document_event,
    save_guard_config as save_autosave_guard_bridge_config,
    save_verification_state as save_autosave_verifications, AutosaveError, AutosaveSnapshot,
    AutosaveVerificationState, WriteStatus,
};
use core_cleaner::{
    execute_cleanup as run_storage_cleanup, scan_storage as run_storage_scan, CleanerError,
    CleanupExecutionReport, StorageCleanupScan,
};
use core_fonts::{
    activation::TempActivationManager, add_local_folder as add_font_local_folder,
    create_group as create_font_shelf_group, export_glyph_index as write_font_glyph_index,
    glyph_index_path as font_glyph_index_path, load_state as load_font_shelf_state,
    persist_state as save_font_shelf_state, remove_local_folder as remove_font_local_folder,
    scan_font_shelf, update_font_metadata as set_font_metadata, FontLicenseTag, FontShelfError,
    FontShelfSnapshot, FontShelfState, FontSource, GlyphIndexDocument,
};
use core_launcher::{
    detect_linked_tools as probe_linked_tools, discover_local_apps as scan_local_apps,
    launch as launch_profile_with_approvals, preflight as preflight_profile,
    probe_public_ip_timezone as fetch_public_ip_timezone, DiscoveredApp, LaunchPlan, LaunchReceipt,
    LauncherError, LauncherProfile, LauncherState, LinkedToolStatus, PublicIpTimezoneHint,
    LAUNCHER_STATE_FILE,
};
use core_plugin::{
    effective_config, import_local_plugin as import_plugin_dir, manifest::ManifestError, storage,
    PluginManifest, PluginRecord, PluginRegistry, PluginsState, RegistryError,
};
use core_runtime::{
    catalog::RUNTIMES_STATE_FILE, default_runtime_specs, detect_external_tool, detect_runtime,
    launch_external_tool as spawn_external_tool, run_cli_plugin_controlled, DetectedLocation,
    ExternalToolCatalog, ExternalToolEntry, MarketplaceIndex, PluginRunReport, RunControl,
    RuntimeError, RuntimeSpec, RuntimesState,
};
use core_system::{
    build_dashboard_snapshot, collect_system_health,
    create_desktop_shortcut as make_desktop_shortcut,
    get_desktop_shortcut_status as query_desktop_shortcut_status, load_activity_state,
    probe_running_creative_apps, record_activity_sample, record_rest_break as mark_rest_break,
    remove_desktop_shortcut as delete_desktop_shortcut, save_activity_state, update_rest_settings,
    ActivityDashboardSnapshot, ActivityState, DesktopShortcutStatus, ShortcutError,
    SystemActivityError, SystemHealthSnapshot,
};
use core_toolkit::{
    clipboard::{
        clean_tracking_url, load_clipboard_state, read_system_clipboard, record_clipboard_text,
        save_clipboard_state, upsert_snippet, write_system_clipboard, ClipboardToolkitState,
    },
    color::{
        load_color_state, make_swatch, parse_hex_color, pick_screen_color_macos, save_color_state,
        ColorPaletteState, ColorSwatch,
    },
    maintenance::{
        check_brew_updates, list_listening_ports, scan_installed_apps_and_leftovers,
        stop_user_port_process, trash_app_leftovers, BrewUpdateReport, InstalledAppAudit,
        ListeningPortEntry,
    },
    ocr::{capture_screen_and_ocr, recognize_image_with_vision, VisionScanResult},
    shelf::{
        add_shelf_paths, build_shelf_views, load_shelf_state, save_shelf_state, FileShelfState,
        ShelfItemView,
    },
    ToolkitError,
};
use core_updater::{
    aip_sync::{inspect_aip_sync_status, AipSyncReport},
    client::{
        check_for_updates, download_and_verify_archive, stream_and_verify_reader,
        StagedUpdatePackage, StreamVerifyTarget, UpdateCheckReport, UpdateCheckStatus,
        UpdateDownloadProgress,
    },
    config::{
        apply_updater_config_update, load_updater_config, save_updater_config, ResolvedSource,
        UpdaterConfig, UpdaterConfigUpdate,
    },
    installer::{
        apply_platform_staged_update, prepare_staged_update, private_staging_dir,
        validate_macos_version, ApplyUpdateReceipt,
    },
    manifest::{current_platform_key, platform_display_label, PlatformAsset, UpdatePackageKind},
    UpdaterError,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Context<'a> = State<'a, Arc<AppContext>>;
type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Serialize)]
pub struct ApiError {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl ApiError {
    fn new(code: &'static str, message: impl ToString) -> Self {
        Self {
            code,
            message: message.to_string(),
            detail: None,
        }
    }
    fn with_detail(code: &'static str, message: impl ToString, detail: impl ToString) -> Self {
        Self {
            code,
            message: message.to_string(),
            detail: Some(detail.to_string()),
        }
    }
    fn missing(id: &str) -> Self {
        Self::new("not_found", format!("未找到：{id}"))
    }
}

impl From<LauncherError> for ApiError {
    fn from(e: LauncherError) -> Self {
        match e {
            LauncherError::InvalidInput(msg) => Self::new("invalid_input", msg),
            LauncherError::NotFound(msg) => Self::new("not_found", msg),
            LauncherError::UnsupportedPlatform(msg) => Self::new("unsupported_platform", msg),
            LauncherError::HookApprovalRequired {
                fingerprint,
                reason,
            } => Self::with_detail("hook_approval_required", reason, fingerprint),
            LauncherError::HookFailed(msg) => Self::new("hook_failed", msg),
            LauncherError::LaunchFailed(msg) => Self::new("launch_failed", msg),
            LauncherError::Network(msg) => Self::new("network_error", msg),
            LauncherError::State(err) => Self::new("state_io", err),
            LauncherError::Io(err) => Self::new("io_error", err),
        }
    }
}

impl From<RuntimeError> for ApiError {
    fn from(e: RuntimeError) -> Self {
        let code = match e {
            RuntimeError::Disabled => "plugin_disabled",
            RuntimeError::PermissionDenied(_) => "permission_denied",
            RuntimeError::BinaryNotFound(_) => "engine_missing",
            RuntimeError::MissingInputFiles | RuntimeError::InvalidInput(_) => "invalid_input",
            RuntimeError::UnsupportedAction(_) => "unsupported_action",
            RuntimeError::PathNotFound(_) => "not_found",
            RuntimeError::State(_) => "state_io",
            _ => "runtime_error",
        };
        Self::new(code, e)
    }
}

impl From<ManifestError> for ApiError {
    fn from(e: ManifestError) -> Self {
        Self::new("invalid_input", e)
    }
}

impl From<RegistryError> for ApiError {
    fn from(e: RegistryError) -> Self {
        Self::new("import_failed", e)
    }
}

impl From<AutosaveError> for ApiError {
    fn from(e: AutosaveError) -> Self {
        match e {
            AutosaveError::State(err) => Self::new("state_io", err),
            AutosaveError::InvalidPath(msg) => Self::new("invalid_input", msg),
            AutosaveError::StaleEvidence => Self::new("stale_evidence", e),
        }
    }
}

impl From<FontShelfError> for ApiError {
    fn from(e: FontShelfError) -> Self {
        match e {
            FontShelfError::State(err) => Self::new("state_io", err),
            FontShelfError::Activation(err) => Self::new("font_activation_failed", err),
            FontShelfError::InvalidFolder(msg) | FontShelfError::InvalidGroup(msg) => {
                Self::new("invalid_input", msg)
            }
            FontShelfError::FontNotFound(msg) => Self::new("not_found", msg),
        }
    }
}

impl From<SystemActivityError> for ApiError {
    fn from(e: SystemActivityError) -> Self {
        match e {
            SystemActivityError::State(err) => Self::new("state_io", err),
            SystemActivityError::InvalidInterval(msg) => Self::new("invalid_input", msg),
        }
    }
}

impl From<ShortcutError> for ApiError {
    fn from(e: ShortcutError) -> Self {
        match e {
            ShortcutError::UnsupportedPlatform(msg) => Self::new("unsupported_platform", msg),
            ShortcutError::TargetUnavailable(msg) => Self::new("not_found", msg),
            ShortcutError::Conflict(msg) => Self::new("conflict", msg),
            ShortcutError::CommandFailed(msg) => Self::new("runtime_error", msg),
            ShortcutError::Io(err) => Self::new("io_error", err),
        }
    }
}

impl From<CleanerError> for ApiError {
    fn from(e: CleanerError) -> Self {
        match e {
            CleanerError::MissingHomeDir => Self::new("not_found", e),
            CleanerError::UnsafePath(msg) => Self::new("permission_denied", msg),
            CleanerError::Io(err) => Self::new("io_error", err),
        }
    }
}

impl From<AssistantError> for ApiError {
    fn from(e: AssistantError) -> Self {
        match e {
            AssistantError::State(err) => Self::new("state_io", err),
            AssistantError::MissingApiKey => Self::new("missing_api_key", e),
            AssistantError::InvalidEndpoint(msg) | AssistantError::InvalidInput(msg) => {
                Self::new("invalid_input", msg)
            }
            AssistantError::Network(msg) => Self::new("network_error", msg),
            AssistantError::Upstream { status, message } => {
                Self::with_detail("upstream_error", format!("HTTP {status}"), message)
            }
        }
    }
}

impl From<ToolkitError> for ApiError {
    fn from(e: ToolkitError) -> Self {
        match e {
            ToolkitError::State(err) => Self::new("state_io", err),
            ToolkitError::InvalidInput(msg) => Self::new("invalid_input", msg),
            ToolkitError::UnsafeOperation(msg) => Self::new("permission_denied", msg),
            ToolkitError::UnsupportedPlatform(msg) => Self::new("unsupported_platform", msg),
            ToolkitError::CommandFailed(msg) => Self::new("runtime_error", msg),
            ToolkitError::Io(err) => Self::new("io_error", err),
        }
    }
}

impl From<UpdaterError> for ApiError {
    fn from(e: UpdaterError) -> Self {
        match e {
            UpdaterError::State(err) => Self::new("state_io", err),
            UpdaterError::InvalidConfig(msg) | UpdaterError::InvalidManifest(msg) => {
                Self::new("invalid_input", msg)
            }
            UpdaterError::Network(msg) => Self::new("network_error", msg),
            UpdaterError::Cancelled => Self::new("cancelled", e),
            UpdaterError::IntegrityMismatch(msg) | UpdaterError::UnsafeArchive(msg) => {
                Self::new("integrity_error", msg)
            }
            UpdaterError::UnsupportedPlatform(msg) => Self::new("unsupported_platform", msg),
            UpdaterError::Io(err) => Self::new("io_error", err),
        }
    }
}

fn lock<T>(state: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    state
        .lock()
        .map_err(|_| ApiError::new("state_lock", "状态锁异常"))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| ApiError::new("worker_failed", e))?
}

struct PluginStore {
    state: PluginsState,
    registry: PluginRegistry,
}

struct CachedTools {
    paths: BTreeMap<String, String>,
    checked: Instant,
    tools: Vec<ExternalToolView>,
}

#[derive(Clone, PartialEq, Eq)]
struct CheckedUpdate {
    version: String,
    asset: PlatformAsset,
}

impl CheckedUpdate {
    fn from_report(report: &UpdateCheckReport) -> Option<Self> {
        if !matches!(report.status, UpdateCheckStatus::UpdateAvailable) {
            return None;
        }
        Some(Self {
            version: report.latest_version.clone()?,
            asset: report.asset.clone()?,
        })
    }

    fn matches_request(
        &self,
        version: &str,
        urls: &[String],
        hash: &str,
        kind: Option<UpdatePackageKind>,
    ) -> bool {
        let mut unique = Vec::new();
        for url in urls.iter().map(|u| u.trim()).filter(|u| !u.is_empty()) {
            if !unique.contains(&url) {
                unique.push(url);
            }
        }
        version == self.version
            && unique == self.asset.candidate_urls()
            && hash.trim().eq_ignore_ascii_case(self.asset.sha256.trim())
            && kind.is_none_or(|k| k == self.asset.inferred_kind())
    }
}

struct ReadyUpdate {
    dir: tempfile::TempDir,
    package: StagedUpdatePackage,
    kind: UpdatePackageKind,
}

#[derive(Default)]
struct UpdateSession {
    check_id: u64,
    checked: Option<CheckedUpdate>,
    ready: Option<ReadyUpdate>,
    active: Option<Arc<AtomicBool>>,
    restarting: bool,
}

impl UpdateSession {
    fn set_checked(&mut self, checked: Option<CheckedUpdate>) {
        if self.checked != checked {
            if let Some(active) = &self.active {
                active.store(true, Ordering::Relaxed);
            }
            self.ready = None;
            self.checked = checked;
        }
    }

    fn invalidate(&mut self) {
        self.check_id += 1;
        self.set_checked(None);
    }
}

pub struct AppContext {
    data_dir: PathBuf,
    resources_dir: PathBuf,
    builtin_plugins_dir: PathBuf,
    registry_dir: PathBuf,
    user_plugins_dir: PathBuf,
    runtimes_dir: PathBuf,
    bridges_dir: PathBuf,
    plugins: Mutex<PluginStore>,
    runtimes: Mutex<RuntimesState>,
    launcher: Mutex<LauncherState>,
    autosave_index_path: PathBuf,
    autosave_verifications: Mutex<AutosaveVerificationState>,
    idle_autosave_config: Mutex<IdleAutosaveConfig>,
    idle_autosave_engine: Mutex<IdleGuardEngine>,
    idle_worker_generation: AtomicU64,
    idle_clock: Instant,
    font_shelf: Mutex<FontShelfState>,
    font_activations: Mutex<TempActivationManager>,
    activity: Mutex<ActivityState>,
    assistant: Mutex<AssistantConfig>,
    assistant_streams: Mutex<HashMap<String, Arc<AtomicBool>>>,
    clipboard: Mutex<ClipboardToolkitState>,
    file_shelf: Mutex<FileShelfState>,
    colors: Mutex<ColorPaletteState>,
    updater: Mutex<UpdaterConfig>,
    update_session: Mutex<UpdateSession>,
    #[cfg(target_os = "macos")]
    keep_awake_child: Mutex<Option<Child>>,
    #[cfg(target_os = "windows")]
    keep_awake_guard: Mutex<Option<crate::keep_awake::KeepAwakeGuard>>,
    catalog: ExternalToolCatalog,
    marketplace: MarketplaceIndex,
    tools_cache: Mutex<Option<CachedTools>>,
    tasks: Mutex<BTreeMap<String, Arc<RunControl>>>,
    output_dirs: Mutex<HashSet<PathBuf>>,
    recovery_backups: Vec<PathBuf>,
    _data_lock: File,
}

pub fn resource_root(resources: &Path) -> io::Result<PathBuf> {
    let has_resources = |dir: &Path| {
        dir.join("plugins").is_dir()
            && ["external-tools.json", "plugins-index.json"]
                .iter()
                .all(|f| dir.join("registry").join(f).is_file())
    };
    if has_resources(resources) {
        return Ok(resources.into());
    }
    #[cfg(debug_assertions)]
    if let Some(dir) = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .filter(|p| has_resources(p))
    {
        return Ok(dir.into());
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!("内置插件和索引缺失：{}", resources.display()),
    ))
}

impl AppContext {
    pub fn initialize(
        data_dir: PathBuf,
        resources: PathBuf,
    ) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        fs::create_dir_all(&data_dir)?;
        let data_dir = data_dir.canonicalize()?;
        let data_lock = storage::lock_file(&data_dir.join(".desktop.lock"))?;
        data_lock.try_lock().map_err(|e| {
            io::Error::other(format!("无法锁定数据目录 {}：{e}", data_dir.display()))
        })?;
        let user_plugins_dir = data_dir.join("plugins");
        let runtimes_dir = data_dir.join("runtimes");
        let bridges_dir = data_dir.join("bridges");
        fs::create_dir_all(&user_plugins_dir)?;
        fs::create_dir_all(&runtimes_dir)?;
        fs::create_dir_all(&bridges_dir)?;
        storage::recover_publications(&user_plugins_dir)?;
        storage::recover_publications(&runtimes_dir)?;
        let builtin_plugins_dir = resources.join("plugins");
        let registry_dir = resources.join("registry");
        let catalog = ExternalToolCatalog::load(&registry_dir.join("external-tools.json"))?;
        let marketplace = MarketplaceIndex::load(&registry_dir.join("plugins-index.json"))?;
        let (state, plugin_backup) =
            storage::load_or_recover(&data_dir.join(core_plugin::state::STATE_FILE_NAME))?;
        let (runtimes, runtime_backup) =
            storage::load_or_recover(&data_dir.join(RUNTIMES_STATE_FILE))?;
        let (launcher, launcher_backup) =
            storage::load_or_recover(&data_dir.join(LAUNCHER_STATE_FILE))?;
        let (autosave_verifications, autosave_backup) = load_autosave_verifications(&data_dir)?;
        let (idle_autosave_config, idle_autosave_backup) = load_idle_config(&data_dir)?;
        let (idle_autosave_events, idle_events_backup) = load_idle_events(&data_dir)?;
        let mut idle_engine = IdleGuardEngine::default();
        idle_engine.hydrate_from_log(idle_autosave_events);
        let (font_shelf, fonts_backup) = load_font_shelf_state(&data_dir)?;
        let (activity, activity_backup) = load_activity_state(&data_dir)?;
        let (assistant, assistant_backup) = load_assistant_config(&data_dir)?;
        let (clipboard, clipboard_backup) = load_clipboard_state(&data_dir)?;
        let (file_shelf, shelf_backup) = load_shelf_state(&data_dir)?;
        let (colors, colors_backup) = load_color_state(&data_dir)?;
        let (updater, updater_backup) = load_updater_config(&data_dir)?;
        let registry = PluginRegistry::scan(Some(&builtin_plugins_dir), &user_plugins_dir, &state);
        Ok(Self {
            data_dir,
            resources_dir: resources,
            user_plugins_dir,
            builtin_plugins_dir,
            runtimes_dir,
            bridges_dir,
            registry_dir,
            catalog,
            marketplace,
            plugins: Mutex::new(PluginStore { state, registry }),
            runtimes: Mutex::new(runtimes),
            launcher: Mutex::new(launcher),
            autosave_index_path: autosave_default_index_path(),
            autosave_verifications: Mutex::new(autosave_verifications),
            idle_autosave_config: Mutex::new(idle_autosave_config),
            idle_autosave_engine: Mutex::new(idle_engine),
            idle_worker_generation: AtomicU64::new(0),
            idle_clock: Instant::now(),
            font_shelf: Mutex::new(font_shelf),
            font_activations: Mutex::default(),
            activity: Mutex::new(activity),
            assistant: Mutex::new(assistant),
            assistant_streams: Mutex::default(),
            clipboard: Mutex::new(clipboard),
            file_shelf: Mutex::new(file_shelf),
            colors: Mutex::new(colors),
            updater: Mutex::new(updater),
            update_session: Mutex::default(),
            #[cfg(target_os = "macos")]
            keep_awake_child: Mutex::default(),
            #[cfg(target_os = "windows")]
            keep_awake_guard: Mutex::default(),
            tools_cache: Mutex::default(),
            tasks: Mutex::default(),
            output_dirs: Mutex::default(),
            recovery_backups: [
                plugin_backup,
                runtime_backup,
                launcher_backup,
                autosave_backup,
                idle_autosave_backup,
                idle_events_backup,
                fonts_backup,
                activity_backup,
                assistant_backup,
                clipboard_backup,
                shelf_backup,
                colors_backup,
                updater_backup,
            ]
            .into_iter()
            .flatten()
            .collect(),
            _data_lock: data_lock,
        })
    }

    fn rescan(&self, store: &mut PluginStore) -> PluginRegistry {
        store.registry = PluginRegistry::scan(
            Some(&self.builtin_plugins_dir),
            &self.user_plugins_dir,
            &store.state,
        );
        store.registry.clone()
    }

    fn update_plugin(
        &self,
        id: &str,
        edit: impl FnOnce(&PluginManifest, &mut PluginsState) -> Result<()>,
    ) -> Result<PluginRegistry> {
        let mut store = lock(&self.plugins)?;
        let record = store
            .registry
            .get(id)
            .ok_or_else(|| ApiError::missing(id))?;
        let mut next = store.state.clone();
        edit(&record.manifest, &mut next)?;
        next.save_atomic(&self.data_dir)
            .map_err(|e| ApiError::new("state_io", e))?;
        let record = store
            .registry
            .plugins
            .iter_mut()
            .find(|r| r.manifest.id == id)
            .unwrap();
        record.enabled = next.is_enabled(&record.manifest);
        record.config = effective_config(&record.manifest, &next);
        store.state = next;
        Ok(store.registry.clone())
    }

    fn update_runtime(&self, edit: impl FnOnce(&mut RuntimesState)) -> Result<()> {
        let mut state = lock(&self.runtimes)?;
        let mut next = state.clone();
        edit(&mut next);
        next.save_atomic(&self.data_dir)?;
        *state = next;
        Ok(())
    }

    fn update_launcher<R>(
        &self,
        edit: impl FnOnce(&mut LauncherState) -> Result<R>,
    ) -> Result<(Vec<LauncherProfile>, R)> {
        let mut state = lock(&self.launcher)?;
        let mut next = state.clone();
        let ret = edit(&mut next)?;
        next.save_atomic(&self.data_dir)?;
        let profiles = next.profiles.clone();
        *state = next;
        Ok((profiles, ret))
    }

    fn external_tools(&self, refresh: bool) -> Result<Vec<ExternalToolView>> {
        let mut cache = lock(&self.tools_cache)?;
        let state = lock(&self.runtimes)?.clone();
        if let Some(cached) = cache.as_ref().filter(|c| {
            !refresh
                && c.paths == state.custom_tool_paths
                && c.checked.elapsed() < Duration::from_secs(30)
        }) {
            return Ok(cached.tools.clone());
        }
        let tools: Vec<_> = self
            .catalog
            .tools
            .iter()
            .filter(|entry| !is_excluded_external_tool(&entry.id))
            .map(|entry| ExternalToolView {
                detected: detect_external_tool(entry, &state),
                custom_path: state.custom_tool_paths.get(&entry.id).cloned(),
                entry: entry.clone(),
            })
            .collect();
        *cache = Some(CachedTools {
            paths: state.custom_tool_paths,
            checked: Instant::now(),
            tools: tools.clone(),
        });
        Ok(tools)
    }

    fn runtime_views(&self) -> Result<Vec<RuntimeView>> {
        let state = lock(&self.runtimes)?.clone();
        Ok(default_runtime_specs()
            .into_iter()
            .map(|spec| RuntimeView {
                detected: detect_runtime(&spec, &state, &self.runtimes_dir),
                custom_path: state.custom_runtime_paths.get(&spec.id).cloned(),
                spec,
            })
            .collect())
    }

    fn openable_dir(&self, path: &Path) -> Result<PathBuf> {
        let path = path
            .canonicalize()
            .map_err(|e| ApiError::new("not_found", e))?;
        if path.is_dir()
            && (path == self.user_plugins_dir
                || path == self.runtimes_dir
                || path == self.bridges_dir
                || lock(&self.output_dirs)?.contains(&path)
                || lock(&self.font_shelf)?
                    .local_folders
                    .iter()
                    .any(|f| Path::new(f) == path))
        {
            return Ok(path);
        }
        Err(ApiError::new(
            "permission_denied",
            "仅可打开插件目录、引擎目录、桥接目录、字体目录或本次会话的输出目录",
        ))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExternalToolView {
    entry: ExternalToolEntry,
    detected: Option<DetectedLocation>,
    custom_path: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct RuntimeView {
    spec: RuntimeSpec,
    detected: Option<DetectedLocation>,
    custom_path: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct AppPathsInfo {
    data_dir: PathBuf,
    user_plugins_dir: PathBuf,
    builtin_plugins_dir: PathBuf,
    runtimes_dir: PathBuf,
    registry_dir: PathBuf,
    platform: &'static str,
    recovery_backups: Vec<PathBuf>,
}

#[tauri::command]
pub async fn list_plugins(ctx: Context<'_>) -> Result<PluginRegistry> {
    let ctx = Arc::clone(&ctx);
    blocking(move || Ok(lock(&ctx.plugins)?.registry.clone())).await
}

#[tauri::command]
pub async fn rescan_plugins(ctx: Context<'_>) -> Result<PluginRegistry> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut store = lock(&ctx.plugins)?;
        Ok(ctx.rescan(&mut store))
    })
    .await
}

#[tauri::command]
pub async fn set_plugin_enabled(
    ctx: Context<'_>,
    plugin_id: String,
    enabled: bool,
) -> Result<PluginRegistry> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        ctx.update_plugin(&plugin_id, |_, state| {
            state.set_enabled(&plugin_id, enabled);
            Ok(())
        })
    })
    .await
}

#[tauri::command]
pub async fn save_plugin_config(
    ctx: Context<'_>,
    plugin_id: String,
    config: Map<String, Value>,
) -> Result<PluginRegistry> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        ctx.update_plugin(&plugin_id, |manifest, state| {
            manifest.validate_config(&config)?;
            state.set_config(&plugin_id, config);
            Ok(())
        })
    })
    .await
}

#[tauri::command]
pub async fn import_local_plugin(
    ctx: Context<'_>,
    source_dir: String,
) -> Result<(PluginManifest, PluginRegistry)> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut store = lock(&ctx.plugins)?;
        let manifest = import_plugin_dir(Path::new(&source_dir), &ctx.user_plugins_dir)?;
        Ok((manifest, ctx.rescan(&mut store)))
    })
    .await
}

#[tauri::command]
pub async fn install_marketplace_plugin(
    ctx: Context<'_>,
    plugin_id: String,
) -> Result<(PluginManifest, PluginRegistry)> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let entry = ctx
            .marketplace
            .plugins
            .iter()
            .find(|p| p.id == plugin_id)
            .ok_or_else(|| ApiError::missing(&plugin_id))?;
        let template_id = entry.template_id.as_deref().ok_or_else(|| {
            ApiError::new(
                "invalid_input",
                format!("扩展「{}」暂未提供可一键安装的模板包", entry.name),
            )
        })?;
        if template_id.is_empty()
            || template_id.contains('/')
            || template_id.contains('\\')
            || template_id.contains("..")
        {
            return Err(ApiError::new("invalid_input", "插件模板标识不合法"));
        }
        let template_dir = ctx.resources_dir.join("templates").join(template_id);
        if !template_dir.is_dir() {
            return Err(ApiError::new(
                "not_found",
                format!("未找到扩展模板目录：{template_id}"),
            ));
        }
        let mut store = lock(&ctx.plugins)?;
        let manifest = import_plugin_dir(&template_dir, &ctx.user_plugins_dir)?;
        Ok((manifest, ctx.rescan(&mut store)))
    })
    .await
}

struct TaskRegistration {
    id: String,
    ctx: Arc<AppContext>,
    control: Arc<RunControl>,
}
impl TaskRegistration {
    fn start(ctx: Arc<AppContext>, id: Option<String>, timeout_secs: Option<u64>) -> Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = id.unwrap_or_else(|| format!("auto-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        let seconds = timeout_secs.unwrap_or(120);
        if id.is_empty() || id.len() > 128 || !(1..=3600).contains(&seconds) {
            return Err(ApiError::new("invalid_input", "任务 ID 或超时设置无效"));
        }
        let control = Arc::new(RunControl {
            timeout: Duration::from_secs(seconds),
            ..RunControl::default()
        });
        {
            let mut tasks = lock(&ctx.tasks)?;
            if tasks.len() >= 2 || tasks.contains_key(&id) {
                return Err(ApiError::new("busy", "已有同名任务或两个任务正在运行"));
            }
            tasks.insert(id.clone(), control.clone());
        }
        Ok(Self { id, ctx, control })
    }
}
impl Drop for TaskRegistration {
    fn drop(&mut self) {
        if let Ok(mut tasks) = self.ctx.tasks.lock() {
            tasks.remove(&self.id);
        }
    }
}

#[derive(Clone, Serialize)]
struct TaskProgress<'a> {
    task_id: &'a str,
    completed: usize,
    total: usize,
    success: bool,
    stdout: &'a str,
    stderr: &'a str,
}

#[tauri::command]
pub async fn run_plugin_action<R: tauri::Runtime>(
    ctx: Context<'_>,
    app: tauri::AppHandle<R>,
    plugin_id: String,
    input_files: Vec<String>,
    config_override: Option<Map<String, Value>>,
    task_id: Option<String>,
    timeout_secs: Option<u64>,
) -> Result<PluginRunReport> {
    let task = TaskRegistration::start(Arc::clone(&ctx), task_id, timeout_secs)?;
    blocking(move || {
        let ctx = &task.ctx;
        let record: PluginRecord = lock(&ctx.plugins)?
            .registry
            .get(&plugin_id)
            .cloned()
            .ok_or_else(|| ApiError::missing(&plugin_id))?;
        let runtimes = lock(&ctx.runtimes)?.clone();
        let paths = input_files
            .into_iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        let report = run_cli_plugin_controlled(
            &record,
            &paths,
            config_override.as_ref(),
            &runtimes,
            &ctx.runtimes_dir,
            &task.control,
            |completed, total, item| {
                let _ = app.emit(
                    "plugin-task-progress",
                    TaskProgress {
                        task_id: &task.id,
                        completed,
                        total,
                        success: item.success,
                        stdout: &item.stdout,
                        stderr: &item.stderr,
                    },
                );
            },
        )?;
        let mut dirs = lock(&ctx.output_dirs)?;
        dirs.extend(
            report
                .items
                .iter()
                .filter_map(|i| i.output_path.as_deref()?.parent()?.canonicalize().ok()),
        );
        Ok(report)
    })
    .await
}

#[tauri::command]
pub fn cancel_plugin_task(ctx: Context<'_>, task_id: String) -> Result<()> {
    let tasks = lock(&ctx.tasks)?;
    tasks
        .get(&task_id)
        .ok_or_else(|| ApiError::missing(&task_id))?
        .cancelled
        .store(true, Ordering::Relaxed);
    Ok(())
}

fn is_excluded_external_tool(tool_id: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        matches!(tool_id, "cc-switch" | "cockpit-tools")
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = tool_id;
        false
    }
}

#[tauri::command]
pub async fn list_external_tools(
    ctx: Context<'_>,
    refresh: Option<bool>,
) -> Result<Vec<ExternalToolView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || ctx.external_tools(refresh.unwrap_or(false))).await
}

#[tauri::command]
pub async fn launch_external_tool(ctx: Context<'_>, tool_id: String) -> Result<()> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        if is_excluded_external_tool(&tool_id) {
            return Err(ApiError::new(
                "unsupported_platform",
                "Windows 版本不包含切号类外部工具",
            ));
        }
        let entry = ctx
            .catalog
            .tools
            .iter()
            .find(|e| e.id == tool_id)
            .ok_or_else(|| ApiError::missing(&tool_id))?;
        let state = lock(&ctx.runtimes)?.clone();
        let loc = detect_external_tool(entry, &state).ok_or_else(|| {
            ApiError::new("engine_missing", format!("尚未检测到「{}」", entry.name))
        })?;
        Ok(spawn_external_tool(&loc.path)?)
    })
    .await
}

#[tauri::command]
pub async fn set_external_tool_path(
    ctx: Context<'_>,
    tool_id: String,
    custom_path: Option<String>,
) -> Result<Vec<ExternalToolView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        if is_excluded_external_tool(&tool_id) {
            return Err(ApiError::new(
                "unsupported_platform",
                "Windows 版本不包含切号类外部工具",
            ));
        }
        if !ctx.catalog.tools.iter().any(|e| e.id == tool_id) {
            return Err(ApiError::missing(&tool_id));
        }
        ctx.update_runtime(|s| s.set_custom_tool_path(&tool_id, custom_path))?;
        ctx.external_tools(true)
    })
    .await
}

#[tauri::command]
pub async fn list_runtimes(ctx: Context<'_>) -> Result<Vec<RuntimeView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || ctx.runtime_views()).await
}

#[tauri::command]
pub async fn set_runtime_path(
    ctx: Context<'_>,
    runtime_id: String,
    custom_path: Option<String>,
) -> Result<Vec<RuntimeView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        ctx.update_runtime(|s| s.set_custom_runtime_path(&runtime_id, custom_path))?;
        ctx.runtime_views()
    })
    .await
}

#[tauri::command]
pub fn get_marketplace_index(ctx: Context<'_>) -> Result<MarketplaceIndex> {
    Ok(ctx.marketplace.clone())
}

#[tauri::command]
pub fn get_app_paths(ctx: Context<'_>) -> AppPathsInfo {
    AppPathsInfo {
        data_dir: ctx.data_dir.clone(),
        user_plugins_dir: ctx.user_plugins_dir.clone(),
        builtin_plugins_dir: ctx.builtin_plugins_dir.clone(),
        runtimes_dir: ctx.runtimes_dir.clone(),
        registry_dir: ctx.registry_dir.clone(),
        platform: std::env::consts::OS,
        recovery_backups: ctx.recovery_backups.clone(),
    }
}

#[tauri::command]
pub async fn open_path_in_os(ctx: Context<'_>, app: tauri::AppHandle, path: String) -> Result<()> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let dir = ctx.openable_dir(Path::new(&path))?;
        app.opener()
            .open_path(dir.to_string_lossy(), None::<&str>)
            .map_err(|e| ApiError::new("open_failed", e))
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridExportFormat {
    Jsx,
    Svg,
}

#[tauri::command]
pub async fn save_layout_grid_export(
    ctx: Context<'_>,
    app: AppHandle,
    format: GridExportFormat,
    contents: String,
) -> Result<Option<String>> {
    if contents.is_empty() || contents.len() > 2 * 1024 * 1024 {
        return Err(ApiError::new("invalid_input", "网格文件为空或超过 2 MiB"));
    }
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (label, ext, name) = match format {
            GridExportFormat::Jsx => ("Illustrator 脚本", "jsx", "grid-guides.jsx"),
            GridExportFormat::Svg => ("SVG 矢量图", "svg", "grid-guides.svg"),
        };
        let mut dialog = app
            .dialog()
            .file()
            .set_title("保存版面网格")
            .set_file_name(name)
            .add_filter(label, &[ext]);
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let Some(chosen) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let path = chosen
            .into_path()
            .map_err(|_| ApiError::new("invalid_input", "请选择本地文件夹"))?;
        if !path
            .extension()
            .and_then(|suffix| suffix.to_str())
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(ext))
        {
            return Err(ApiError::new(
                "invalid_input",
                format!("文件名须以 .{ext} 结尾"),
            ));
        }
        let parent = path
            .parent()
            .and_then(|dir| dir.canonicalize().ok())
            .ok_or_else(|| ApiError::new("invalid_input", "保存位置不可用"))?;
        let save_error = |_| ApiError::new("save_failed", "保存失败，请检查目录权限或文件占用");
        let mut staged = tempfile::NamedTempFile::new_in(&parent).map_err(save_error)?;
        staged.write_all(contents.as_bytes()).map_err(save_error)?;
        staged.as_file().sync_all().map_err(save_error)?;
        staged.persist(&path).map_err(|e| save_error(e.error))?;
        lock(&ctx.output_dirs)?.insert(parent.clone());
        Ok(Some(parent.to_string_lossy().into_owned()))
    })
    .await
}

#[tauri::command]
pub async fn list_launch_profiles(ctx: Context<'_>) -> Result<Vec<LauncherProfile>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || Ok(lock(&ctx.launcher)?.profiles.clone())).await
}

#[tauri::command]
pub async fn save_launch_profile(
    ctx: Context<'_>,
    profile: LauncherProfile,
) -> Result<Vec<LauncherProfile>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (profiles, _) = ctx.update_launcher(|state| {
            state.upsert_profile(profile)?;
            Ok(())
        })?;
        Ok(profiles)
    })
    .await
}

#[tauri::command]
pub async fn delete_launch_profile(
    ctx: Context<'_>,
    profile_id: String,
) -> Result<Vec<LauncherProfile>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (profiles, removed) =
            ctx.update_launcher(|state| Ok(state.remove_profile(&profile_id)))?;
        if !removed {
            return Err(ApiError::missing(&profile_id));
        }
        Ok(profiles)
    })
    .await
}

#[tauri::command]
pub async fn discover_local_apps() -> Result<Vec<DiscoveredApp>> {
    blocking(move || Ok(scan_local_apps())).await
}

#[tauri::command]
pub async fn detect_linked_account_tools() -> Result<Vec<LinkedToolStatus>> {
    blocking(move || Ok(probe_linked_tools())).await
}

#[tauri::command]
pub async fn preflight_launch_profile(
    ctx: Context<'_>,
    profile: LauncherProfile,
) -> Result<LaunchPlan> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let approvals = lock(&ctx.launcher)?.approvals.clone();
        Ok(preflight_profile(&profile, &approvals)?)
    })
    .await
}

#[tauri::command]
pub async fn execute_launch_profile(
    ctx: Context<'_>,
    profile_id: String,
    approve_hook_fingerprint: Option<String>,
) -> Result<LaunchReceipt> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (profile, mut approvals) = {
            let guard = lock(&ctx.launcher)?;
            let profile = guard
                .get_profile(&profile_id)
                .cloned()
                .ok_or_else(|| ApiError::missing(&profile_id))?;
            (profile, guard.approvals.clone())
        };
        let prev_approval = approvals.get(&profile_id).cloned();
        let receipt = launch_profile_with_approvals(
            &profile,
            approve_hook_fingerprint.as_deref(),
            &mut approvals,
        )?;
        let updated_approval = approvals.get(&profile_id).cloned();
        if updated_approval != prev_approval {
            if let Some(rec) = updated_approval {
                ctx.update_launcher(|state| {
                    state.approvals.insert(profile_id.clone(), rec);
                    Ok(())
                })?;
            }
        }
        Ok(receipt)
    })
    .await
}

#[tauri::command]
pub async fn probe_public_ip_timezone() -> Result<PublicIpTimezoneHint> {
    blocking(move || Ok(fetch_public_ip_timezone()?)).await
}

// ── System Health & Creative Activity Dashboard ─────────────────────────────

#[tauri::command]
pub async fn get_system_health() -> Result<SystemHealthSnapshot> {
    blocking(move || Ok(collect_system_health())).await
}

#[tauri::command]
pub async fn get_desktop_shortcut_status() -> Result<DesktopShortcutStatus> {
    blocking(move || Ok(query_desktop_shortcut_status())).await
}

#[tauri::command]
pub async fn create_desktop_shortcut() -> Result<DesktopShortcutStatus> {
    blocking(move || Ok(make_desktop_shortcut()?)).await
}

#[tauri::command]
pub async fn remove_desktop_shortcut() -> Result<DesktopShortcutStatus> {
    blocking(move || Ok(delete_desktop_shortcut()?)).await
}

#[tauri::command]
pub async fn get_activity_dashboard(ctx: Context<'_>) -> Result<ActivityDashboardSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (running, _) = probe_running_creative_apps();
        let state = lock(&ctx.activity)?.clone();
        Ok(build_dashboard_snapshot(
            &state,
            &running,
            chrono::Local::now(),
        ))
    })
    .await
}

#[tauri::command]
pub async fn sample_creative_activity(
    ctx: Context<'_>,
    delta_seconds: Option<u64>,
    toolbox_active: Option<bool>,
) -> Result<ActivityDashboardSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (running, _) = probe_running_creative_apps();
        let now = chrono::Local::now();
        let mut guard = lock(&ctx.activity)?;
        let mut next = guard.clone();
        record_activity_sample(
            &mut next,
            &running,
            toolbox_active.unwrap_or(true),
            delta_seconds.unwrap_or(60),
            now,
        );
        save_activity_state(&ctx.data_dir, &next)?;
        let snapshot = build_dashboard_snapshot(&next, &running, now);
        *guard = next;
        Ok(snapshot)
    })
    .await
}

#[tauri::command]
pub async fn record_rest_break(ctx: Context<'_>) -> Result<ActivityDashboardSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (running, _) = probe_running_creative_apps();
        let now = chrono::Local::now();
        let mut guard = lock(&ctx.activity)?;
        let mut next = guard.clone();
        mark_rest_break(&mut next, now);
        save_activity_state(&ctx.data_dir, &next)?;
        let snapshot = build_dashboard_snapshot(&next, &running, now);
        *guard = next;
        Ok(snapshot)
    })
    .await
}

#[tauri::command]
pub async fn save_rest_reminder_settings(
    ctx: Context<'_>,
    enabled: bool,
    interval_minutes: u32,
) -> Result<ActivityDashboardSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (running, _) = probe_running_creative_apps();
        let now = chrono::Local::now();
        let mut guard = lock(&ctx.activity)?;
        let mut next = guard.clone();
        update_rest_settings(&mut next, enabled, interval_minutes)?;
        save_activity_state(&ctx.data_dir, &next)?;
        let snapshot = build_dashboard_snapshot(&next, &running, now);
        *guard = next;
        Ok(snapshot)
    })
    .await
}

// ── Autosave Guard (Read-Only Adapter + Reopen Verification) ────────────────

fn autosave_snapshot(
    ctx: &AppContext,
    verifications: &AutosaveVerificationState,
) -> AutosaveSnapshot {
    let mut snapshot = inspect_autosave_index(&ctx.autosave_index_path, verifications);
    merge_idle_document_history(&mut snapshot, &ctx.data_dir, verifications);
    attach_autosave_bridge_state(&mut snapshot, &ctx.data_dir);
    snapshot
}

#[tauri::command]
pub async fn get_autosave_status(ctx: Context<'_>) -> Result<AutosaveSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let verifications = lock(&ctx.autosave_verifications)?.clone();
        Ok(autosave_snapshot(&ctx, &verifications))
    })
    .await
}

#[tauri::command]
pub async fn save_autosave_guard_config(
    ctx: Context<'_>,
    enabled: bool,
    interval_minutes: u32,
    only_saved_documents: Option<bool>,
) -> Result<AutosaveSnapshot> {
    if !cfg!(target_os = "macos") {
        return Err(ApiError::new(
            "unsupported_platform",
            "Illustrator 原生保存守护仅支持 macOS，请在独立的 Autosave Lite 中设置 Windows 自动保存",
        ));
    }
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        save_autosave_guard_bridge_config(
            &ctx.data_dir,
            enabled,
            interval_minutes,
            only_saved_documents.unwrap_or(true),
        )?;
        let verifications = lock(&ctx.autosave_verifications)?.clone();
        Ok(autosave_snapshot(&ctx, &verifications))
    })
    .await
}

#[tauri::command]
pub async fn mark_autosave_reopen_verified(
    ctx: Context<'_>,
    doc_path: String,
    observed_mtime: Option<f64>,
    verified: bool,
) -> Result<AutosaveSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.autosave_verifications)?;
        let mut next = guard.clone();
        set_autosave_reopen_verified_with_bridge(
            &mut next,
            &ctx.autosave_index_path,
            Some(&ctx.data_dir),
            &doc_path,
            observed_mtime,
            verified,
        )?;
        save_autosave_verifications(&ctx.data_dir, &next)?;
        *guard = next.clone();
        drop(guard);
        Ok(autosave_snapshot(&ctx, &next))
    })
    .await
}

fn is_aip_coordinator_recently_active(data_dir: &Path) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let hb_path = data_dir.join("bridges").join("aip-autosave-heartbeat.json");
    let Ok(bytes) = fs::read(&hb_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    let enabled = val.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let last_tick = val.get("last_tick_ts").and_then(Value::as_i64).unwrap_or(0);
    if !enabled || last_tick <= 0 {
        return false;
    }
    let now = chrono::Utc::now().timestamp();
    (now - last_tick).abs() <= 180
}

fn build_idle_snapshot(ctx: &AppContext) -> Result<IdleRuntimeSnapshot> {
    let cfg = lock(&ctx.idle_autosave_config)?.clone();
    let engine = lock(&ctx.idle_autosave_engine)?;
    let running = ctx.idle_worker_generation.load(Ordering::Relaxed) & 1 != 0;
    let aip_active = is_aip_coordinator_recently_active(&ctx.data_dir);
    Ok(engine.snapshot(&cfg, running, aip_active))
}

fn read_file_mtime_secs(path: &str) -> Option<f64> {
    fs::metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
}

fn spawn_idle_disk_mtime_watcher(
    data_dir: PathBuf,
    doc_path: String,
    requested_at: f64,
    baseline_mtime: Option<f64>,
    app: Option<AppHandle>,
) {
    let _ = record_idle_document_event(
        &data_dir,
        &doc_path,
        WriteStatus::Requested,
        requested_at,
        baseline_mtime,
    );
    std::thread::spawn(move || {
        let mut observed_new_mtime: Option<f64> = None;
        let mut stable_ticks = 0u8;
        for _ in 0..12 {
            std::thread::sleep(Duration::from_secs(2));
            let current = read_file_mtime_secs(&doc_path);
            let changed = match (baseline_mtime, current) {
                (Some(prev), Some(now)) => now > prev + 0.001,
                (None, Some(_)) => true,
                _ => false,
            };
            if changed {
                if observed_new_mtime
                    .map(|m| (m - current.unwrap_or(0.0)).abs() <= 0.001)
                    .unwrap_or(false)
                {
                    stable_ticks += 1;
                } else {
                    observed_new_mtime = current;
                    stable_ticks = 1;
                }
                if stable_ticks >= 2 {
                    let _ = record_idle_document_event(
                        &data_dir,
                        &doc_path,
                        WriteStatus::Updated,
                        requested_at,
                        observed_new_mtime,
                    );
                    if let Some(handle) = &app {
                        let _ = handle.emit("autosave-snapshot-updated", &doc_path);
                    }
                    return;
                }
            }
        }
        let final_status = if observed_new_mtime.is_some() {
            WriteStatus::Updated
        } else {
            WriteStatus::Unconfirmed
        };
        let _ = record_idle_document_event(
            &data_dir,
            &doc_path,
            final_status,
            requested_at,
            observed_new_mtime.or(baseline_mtime),
        );
        if let Some(handle) = &app {
            let _ = handle.emit("autosave-snapshot-updated", &doc_path);
        }
    });
}

#[cfg(target_os = "macos")]
fn send_idle_reminder_notification(app_name: &str, idle_secs: f64) {
    let body = format!("{app_name} 已空闲 {idle_secs:.1}s，建议按 ⌘S 保存当前文档");
    let script = r#"on run argv
display notification (item 1 of argv) with title "创作工具箱 · 闲时保存提醒"
end run"#;
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", script, &body])
        .output();
}

#[cfg(not(target_os = "macos"))]
fn send_idle_reminder_notification(_app_name: &str, _idle_secs: f64) {}

pub fn ensure_idle_autosave_worker(ctx: Arc<AppContext>, app: Option<AppHandle>) {
    let should_run = lock(&ctx.idle_autosave_config)
        .map(|c| c.master_enabled)
        .unwrap_or(false);
    if !should_run {
        ctx.stop_idle_worker();
        return;
    }
    // An odd generation identifies one running worker. A cancelled worker cannot
    // observe a newer enable operation and resume with an old clock or configuration.
    let Some(generation) = ctx.set_idle_worker_running(true) else {
        return;
    };
    let started_at = ctx.idle_clock;
    std::thread::spawn(move || {
        while ctx.idle_worker_generation.load(Ordering::SeqCst) == generation {
            let cfg = match ctx.idle_autosave_config.lock() {
                Ok(g) => g.clone(),
                Err(_) => break,
            };
            if !cfg.master_enabled {
                break;
            }
            let aip_active = is_aip_coordinator_recently_active(&ctx.data_dir);
            if let Some(obs) = probe_foreground_observation() {
                let now_secs = started_at.elapsed().as_secs_f64();
                let decision = ctx
                    .idle_autosave_engine
                    .lock()
                    .map(|mut eng| eng.evaluate_tick(&cfg, &obs, now_secs, aip_active))
                    .unwrap_or(TickDecision::NoMatch);

                let maybe_event = match decision {
                    TickDecision::Skipped {
                        rule_id,
                        kind,
                        reason,
                    } if !matches!(kind, IdleActivityKind::SkippedBusy) => {
                        let app_name = cfg
                            .rules
                            .iter()
                            .find(|r| r.id == rule_id)
                            .map(|r| r.app_name.clone())
                            .unwrap_or_else(|| obs.app_name.clone());
                        Some(IdleActivityEvent {
                            timestamp: chrono::Utc::now().to_rfc3339(),
                            rule_id,
                            app_name,
                            window_title: obs.window_title.clone(),
                            idle_secs: (obs.idle_secs * 10.0).round() / 10.0,
                            kind,
                            message: reason,
                        })
                    }
                    TickDecision::Execute {
                        rule_id,
                        app_name,
                        effective_mode,
                    } => {
                        let now_iso = chrono::Utc::now().to_rfc3339();
                        let idle_rounded = (obs.idle_secs * 10.0).round() / 10.0;
                        match effective_mode {
                            IdleGuardMode::Observe => Some(IdleActivityEvent {
                                timestamp: now_iso,
                                rule_id,
                                app_name: app_name.clone(),
                                window_title: obs.window_title.clone(),
                                idle_secs: idle_rounded,
                                kind: IdleActivityKind::Observed,
                                message: format!(
                                    "观察模式：检测到 {app_name} 空闲 {idle_rounded}s（未发送快捷键）"
                                ),
                            }),
                            IdleGuardMode::Notify => {
                                if let Ok(mut eng) = ctx.idle_autosave_engine.lock() {
                                    eng.total_reminders = eng.total_reminders.saturating_add(1);
                                }
                                send_idle_reminder_notification(&app_name, idle_rounded);
                                Some(IdleActivityEvent {
                                    timestamp: now_iso,
                                    rule_id,
                                    app_name: app_name.clone(),
                                    window_title: obs.window_title.clone(),
                                    idle_secs: idle_rounded,
                                    kind: IdleActivityKind::Reminded,
                                    message: format!(
                                        "提醒模式：{app_name} 已空闲 {idle_rounded}s，建议按保存快捷键落盘"
                                    ),
                                })
                            }
                            IdleGuardMode::Autosave => {
                                if let Some(rule) = cfg.rules.iter().find(|r| r.id == rule_id) {
                                    let baseline_mtime = obs
                                        .document_path
                                        .as_deref()
                                        .and_then(read_file_mtime_secs);
                                    let requested_at =
                                        chrono::Utc::now().timestamp_millis() as f64 / 1000.0;
                                    match dispatch_save_shortcut(rule, &obs) {
                                        Ok(()) => {
                                            if let Ok(mut eng) = ctx.idle_autosave_engine.lock() {
                                                eng.record_save_sent(
                                                    &rule_id,
                                                    started_at.elapsed().as_secs_f64(),
                                                );
                                            }
                                            if let Some(doc_path) = obs.document_path.clone() {
                                                spawn_idle_disk_mtime_watcher(
                                                    ctx.data_dir.clone(),
                                                    doc_path,
                                                    requested_at,
                                                    baseline_mtime,
                                                    app.clone(),
                                                );
                                            }
                                            Some(IdleActivityEvent {
                                                timestamp: now_iso,
                                                rule_id,
                                                app_name: app_name.clone(),
                                                window_title: obs.window_title.clone(),
                                                idle_secs: idle_rounded,
                                                kind: IdleActivityKind::SaveSent,
                                                message: if obs.document_path.is_some() {
                                                    format!(
                                                        "已向 {app_name} 发送闲时保存快捷键并启动磁盘落盘核验（空闲 {idle_rounded}s）"
                                                    )
                                                } else {
                                                    format!(
                                                        "已向 {app_name} 发送闲时保存快捷键（空闲 {idle_rounded}s）"
                                                    )
                                                },
                                            })
                                        }
                                        Err(err) => Some(IdleActivityEvent {
                                            timestamp: now_iso,
                                            rule_id,
                                            app_name,
                                            window_title: obs.window_title.clone(),
                                            idle_secs: idle_rounded,
                                            kind: IdleActivityKind::Error,
                                            message: err,
                                        }),
                                    }
                                } else {
                                    None
                                }
                            }
                        }
                    }
                    _ => None,
                };

                if let Some(ev) = maybe_event {
                    let persisted = if let Ok(mut eng) = ctx.idle_autosave_engine.lock() {
                        eng.push_event(ev.clone());
                        Some(eng.to_persisted_log())
                    } else {
                        None
                    };
                    if let Some(log) = persisted {
                        let _ = save_idle_events(&ctx.data_dir, &log);
                    }
                    if let Some(handle) = &app {
                        let _ = handle.emit("autosave-idle-event", &ev);
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        let _ = ctx.idle_worker_generation.compare_exchange(
            generation,
            generation.wrapping_add(1),
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
    });
}

#[tauri::command]
pub async fn get_idle_autosave_state(ctx: Context<'_>) -> Result<IdleRuntimeSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || build_idle_snapshot(&ctx)).await
}

#[tauri::command]
pub async fn save_idle_autosave_config(
    app: AppHandle,
    ctx: Context<'_>,
    master_enabled: bool,
    global_mode: IdleGuardMode,
) -> Result<IdleRuntimeSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.idle_autosave_config)?;
        let mut next = guard.clone();
        next.master_enabled = master_enabled;
        next.global_mode = global_mode;
        save_idle_config(&ctx.data_dir, &next)?;
        *guard = next;
        drop(guard);
        ensure_idle_autosave_worker(Arc::clone(&ctx), Some(app));
        build_idle_snapshot(&ctx)
    })
    .await
}

#[tauri::command]
pub async fn upsert_idle_autosave_rule(
    ctx: Context<'_>,
    rule: IdleRule,
) -> Result<IdleRuntimeSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let normalized = normalize_idle_rule(rule)?;
        let mut guard = lock(&ctx.idle_autosave_config)?;
        let mut next = guard.clone();
        if let Some(existing) = next.rules.iter_mut().find(|r| r.id == normalized.id) {
            *existing = normalized;
        } else {
            next.rules.push(normalized);
        }
        save_idle_config(&ctx.data_dir, &next)?;
        *guard = next;
        drop(guard);
        build_idle_snapshot(&ctx)
    })
    .await
}

#[tauri::command]
pub async fn delete_idle_autosave_rule(
    ctx: Context<'_>,
    rule_id: String,
) -> Result<IdleRuntimeSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.idle_autosave_config)?;
        let mut next = guard.clone();
        let before = next.rules.len();
        next.rules.retain(|r| r.id != rule_id);
        if next.rules.len() == before {
            return Err(ApiError::missing(&rule_id));
        }
        save_idle_config(&ctx.data_dir, &next)?;
        *guard = next;
        drop(guard);
        build_idle_snapshot(&ctx)
    })
    .await
}

#[tauri::command]
pub async fn clear_idle_autosave_events(ctx: Context<'_>) -> Result<IdleRuntimeSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let log = {
            let mut eng = lock(&ctx.idle_autosave_engine)?;
            eng.clear_events();
            eng.to_persisted_log()
        };
        save_idle_events(&ctx.data_dir, &log)?;
        build_idle_snapshot(&ctx)
    })
    .await
}

// ── Font Shelf & Illustrator Native .aip Bridge ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AipStartupStatus {
    pub plugin: String,
    pub version: String,
    pub startup_err: i32,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AipScanCandidate {
    pub font_id: String,
    pub family: String,
    pub style: String,
    pub postscript_name: String,
    pub score: f64,
    pub confidence: String,
    pub requires_temp_activation: bool,
    #[serde(default)]
    pub ambiguous_top2: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AipLastScanReport {
    #[serde(default)]
    pub timestamp: i64,
    #[serde(default)]
    pub selected_paths: usize,
    #[serde(default)]
    pub clustered_glyph_cells: usize,
    #[serde(default)]
    pub evaluated_fonts: usize,
    #[serde(default)]
    pub ocr_ok: bool,
    #[serde(default)]
    pub recognized_text: String,
    #[serde(default)]
    pub ocr_confidence: f64,
    #[serde(default)]
    pub estimated_font_size_pt: f64,
    #[serde(default)]
    pub written_back: bool,
    #[serde(default)]
    pub applied_font: String,
    #[serde(default)]
    pub backup_layer: String,
    #[serde(default)]
    pub candidates: Vec<AipScanCandidate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AipBridgeStatus {
    pub glyph_index_path: String,
    pub glyph_index_exists: bool,
    pub glyph_index_generated_at: Option<String>,
    pub indexed_font_count: usize,
    pub uninstalled_local_font_count: usize,
    pub active_temp_font_count: usize,
    pub plugin_bundle_detected: bool,
    pub detected_plugin_paths: Vec<String>,
    pub sdk_present_in_workspace: bool,
    pub engine_source_dir: String,
    pub plugin_startup: Option<AipStartupStatus>,
    pub last_scan: Option<AipLastScanReport>,
}

fn detect_installed_aip_bundles() -> Vec<String> {
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut paths = Vec::new();
    #[cfg(target_os = "macos")]
    {
        if let Ok(entries) = fs::read_dir("/Applications") {
            for entry in entries.filter_map(std::result::Result::ok) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with("Adobe Illustrator") {
                    for sub in ["Plug-ins.localized", "Plug-ins"] {
                        let candidate = entry.path().join(sub).join("CTTextRecovery.aip");
                        if candidate.exists() {
                            paths.push(candidate.display().to_string());
                        }
                    }
                }
            }
        }
    }
    paths
}

#[tauri::command]
pub async fn get_font_shelf(
    ctx: Context<'_>,
    include_system_fonts: Option<bool>,
) -> Result<FontShelfSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let state = lock(&ctx.font_shelf)?.clone();
        let activations = lock(&ctx.font_activations)?;
        Ok(scan_font_shelf(
            &ctx.data_dir,
            &state,
            &activations,
            include_system_fonts.unwrap_or(true),
        ))
    })
    .await
}

#[tauri::command]
pub async fn add_font_folder(ctx: Context<'_>, folder_path: String) -> Result<FontShelfSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.font_shelf)?;
        let mut next = guard.clone();
        add_font_local_folder(&mut next, Path::new(&folder_path))?;
        save_font_shelf_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        drop(guard);
        let activations = lock(&ctx.font_activations)?;
        Ok(scan_font_shelf(&ctx.data_dir, &next, &activations, true))
    })
    .await
}

#[tauri::command]
pub async fn remove_font_folder(
    ctx: Context<'_>,
    folder_path: String,
) -> Result<FontShelfSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.font_shelf)?;
        let mut next = guard.clone();
        remove_font_local_folder(&mut next, &folder_path);
        save_font_shelf_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        drop(guard);
        let activations = lock(&ctx.font_activations)?;
        Ok(scan_font_shelf(&ctx.data_dir, &next, &activations, true))
    })
    .await
}

#[tauri::command]
pub async fn create_font_group(ctx: Context<'_>, name: String) -> Result<FontShelfSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.font_shelf)?;
        let mut next = guard.clone();
        create_font_shelf_group(&mut next, &name)?;
        save_font_shelf_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        drop(guard);
        let activations = lock(&ctx.font_activations)?;
        Ok(scan_font_shelf(&ctx.data_dir, &next, &activations, true))
    })
    .await
}

#[tauri::command]
pub async fn update_font_metadata(
    ctx: Context<'_>,
    font_id: String,
    license_tag: FontLicenseTag,
    group_ids: Vec<String>,
    notes: Option<String>,
) -> Result<FontShelfSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.font_shelf)?;
        let mut next = guard.clone();
        set_font_metadata(&mut next, &font_id, license_tag, group_ids, notes);
        save_font_shelf_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        drop(guard);
        let activations = lock(&ctx.font_activations)?;
        Ok(scan_font_shelf(&ctx.data_dir, &next, &activations, true))
    })
    .await
}

#[tauri::command]
pub async fn toggle_font_temp_activation(
    ctx: Context<'_>,
    font_id: String,
    active: bool,
) -> Result<FontShelfSnapshot> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let state = lock(&ctx.font_shelf)?.clone();
        let mut activations = lock(&ctx.font_activations)?;
        if active {
            let local_snap = scan_font_shelf(&ctx.data_dir, &state, &activations, false);
            let target = local_snap
                .fonts
                .iter()
                .find(|f| f.id == font_id && f.source == FontSource::LocalFolder)
                .ok_or_else(|| {
                    ApiError::new("not_found", format!("未在本地字体目录中找到：{font_id}"))
                })?;
            activations
                .activate(&font_id, Path::new(&target.path))
                .map_err(FontShelfError::from)?;
        } else {
            activations.deactivate(&font_id);
        }
        Ok(scan_font_shelf(&ctx.data_dir, &state, &activations, true))
    })
    .await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontPreviewBytes {
    pub font_id: String,
    pub mime: String,
    pub data_base64: String,
}

fn encode_base64_standard(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[tauri::command]
pub async fn read_font_preview_bytes(
    ctx: Context<'_>,
    font_id: String,
) -> Result<FontPreviewBytes> {
    const MAX_FONT_PREVIEW_BYTES: u64 = 25 * 1024 * 1024;
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let state = lock(&ctx.font_shelf)?.clone();
        let activations = lock(&ctx.font_activations)?;
        let local_snap = scan_font_shelf(&ctx.data_dir, &state, &activations, false);
        let target = local_snap
            .fonts
            .iter()
            .find(|f| f.id == font_id && f.source == FontSource::LocalFolder)
            .ok_or_else(|| {
                ApiError::new("not_found", format!("未在本地字体库中找到：{font_id}"))
            })?;
        let path = Path::new(&target.path);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let mime = match ext.as_str() {
            "ttf" => "font/ttf",
            "otf" => "font/otf",
            "woff" => "font/woff",
            "woff2" => "font/woff2",
            _ => {
                return Err(ApiError::new(
                    "unsupported_format",
                    format!("浏览器 FontFace 暂不支持 .{ext} 容器直接预览"),
                ))
            }
        };
        let meta = fs::metadata(path)
            .map_err(|e| ApiError::new("io_error", format!("读取字体文件失败：{e}")))?;
        if !meta.is_file() {
            return Err(ApiError::new("invalid_path", "目标字体不是有效文件"));
        }
        if meta.len() > MAX_FONT_PREVIEW_BYTES {
            return Err(ApiError::new(
                "file_too_large",
                "字体文件超过 25 MiB 实时预览上限",
            ));
        }
        let bytes = fs::read(path)
            .map_err(|e| ApiError::new("io_error", format!("读取字体字节失败：{e}")))?;
        Ok(FontPreviewBytes {
            font_id,
            mime: mime.to_string(),
            data_base64: encode_base64_standard(&bytes),
        })
    })
    .await
}

#[tauri::command]
pub async fn export_font_glyph_index(
    ctx: Context<'_>,
    include_system_fonts: Option<bool>,
) -> Result<GlyphIndexDocument> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let state = lock(&ctx.font_shelf)?.clone();
        let activations = lock(&ctx.font_activations)?;
        let snap = scan_font_shelf(
            &ctx.data_dir,
            &state,
            &activations,
            include_system_fonts.unwrap_or(true),
        );
        Ok(write_font_glyph_index(&ctx.data_dir, &snap)?)
    })
    .await
}

#[tauri::command]
pub async fn get_aip_bridge_status(ctx: Context<'_>) -> Result<AipBridgeStatus> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let index_path = font_glyph_index_path(&ctx.data_dir);
        let (exists, generated_at, indexed_count, uninstalled_count) =
            if let Ok(bytes) = fs::read(&index_path) {
                if let Ok(doc) = serde_json::from_slice::<GlyphIndexDocument>(&bytes) {
                    let uninstalled = doc
                        .fonts
                        .iter()
                        .filter(|f| f.source == FontSource::LocalFolder && !f.activated)
                        .count();
                    (true, Some(doc.generated_at), doc.fonts.len(), uninstalled)
                } else {
                    (true, None, 0, 0)
                }
            } else {
                (false, None, 0, 0)
            };
        let active_temp_font_count = lock(&ctx.font_activations)?.active_ids().len();
        let detected_plugin_paths = detect_installed_aip_bundles();
        let workspace_parent = ctx.resources_dir.parent().unwrap_or(&ctx.resources_dir);
        let sdk_present_in_workspace = workspace_parent
            .join(".runtime")
            .join("illustrator-sdk-2026")
            .join("illustratorapi")
            .is_dir();
        let engine_source_dir = ctx
            .resources_dir
            .join("native-extensions")
            .join("illustrator-aip")
            .display()
            .to_string();

        let bridge_dir = ctx.data_dir.join("bridges");
        let plugin_startup = fs::read(bridge_dir.join("aip-startup.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AipStartupStatus>(&bytes).ok());
        let last_scan = fs::read(bridge_dir.join("last-illustrator-scan.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AipLastScanReport>(&bytes).ok());

        Ok(AipBridgeStatus {
            glyph_index_path: index_path.display().to_string(),
            glyph_index_exists: exists,
            glyph_index_generated_at: generated_at,
            indexed_font_count: indexed_count,
            uninstalled_local_font_count: uninstalled_count,
            active_temp_font_count,
            plugin_bundle_detected: !detected_plugin_paths.is_empty(),
            detected_plugin_paths,
            sdk_present_in_workspace,
            engine_source_dir,
            plugin_startup,
            last_scan,
        })
    })
    .await
}

// ── BYOK DeepSeek Harness Assistant ─────────────────────────────────────────

#[tauri::command]
pub async fn get_assistant_config(ctx: Context<'_>) -> Result<AssistantConfigView> {
    let ctx = Arc::clone(&ctx);
    blocking(move || Ok(lock(&ctx.assistant)?.to_view())).await
}

#[tauri::command]
pub async fn save_assistant_config(
    ctx: Context<'_>,
    update: AssistantConfigUpdate,
) -> Result<AssistantConfigView> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.assistant)?;
        let mut next = guard.clone();
        update_assistant_config_state(&mut next, update)?;
        save_assistant_config_file(&ctx.data_dir, &next)?;
        let view = next.to_view();
        *guard = next;
        Ok(view)
    })
    .await
}

#[tauri::command]
pub async fn search_assistant_docs(
    ctx: Context<'_>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<DocSnippet>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        Ok(search_assistant_knowledge(
            std::slice::from_ref(&ctx.resources_dir),
            &query,
            limit.unwrap_or(5).min(12),
        ))
    })
    .await
}

#[tauri::command]
pub async fn ask_assistant(
    ctx: Context<'_>,
    message: String,
    history: Vec<ChatMessage>,
) -> Result<AssistantReply> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let cfg = lock(&ctx.assistant)?.clone();
        Ok(query_assistant_llm(
            &cfg,
            std::slice::from_ref(&ctx.resources_dir),
            &message,
            &history,
        )?)
    })
    .await
}

#[tauri::command]
pub async fn ask_assistant_stream(
    app: AppHandle,
    ctx: Context<'_>,
    request_id: String,
    message: String,
    history: Vec<ChatMessage>,
    page_context: Option<String>,
) -> Result<AssistantReply> {
    let ctx = Arc::clone(&ctx);
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut streams = lock(&ctx.assistant_streams)?;
        streams.insert(request_id.clone(), Arc::clone(&cancel_flag));
    }

    let req_id_for_cleanup = request_id.clone();
    let ctx_for_cleanup = Arc::clone(&ctx);
    let res = blocking(move || {
        let cfg = lock(&ctx.assistant)?.clone();
        let res_dir = ctx.resources_dir.clone();
        query_assistant_llm_stream(
            &cfg,
            std::slice::from_ref(&res_dir),
            &message,
            &history,
            page_context.as_deref(),
            &cancel_flag,
            |content_delta, reasoning_delta, model_opt| {
                let _ = app.emit(
                    "assistant://chunk",
                    StreamChunkPayload {
                        request_id: request_id.clone(),
                        content_delta: content_delta.to_string(),
                        reasoning_delta: reasoning_delta.to_string(),
                        model: model_opt.map(ToString::to_string),
                    },
                );
            },
        )
        .map_err(ApiError::from)
    })
    .await;

    if let Ok(mut streams) = lock(&ctx_for_cleanup.assistant_streams) {
        streams.remove(&req_id_for_cleanup);
    }
    res
}

#[tauri::command]
pub async fn cancel_assistant_stream(ctx: Context<'_>, request_id: String) -> Result<()> {
    let streams = lock(&ctx.assistant_streams)?;
    if let Some(flag) = streams.get(&request_id) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

// ── Floating Independent OS Windows (AI Assistant & Telemetry HUD) ──────────

pub fn toggle_floating_window_impl(
    app: &AppHandle,
    label: &str,
    title: &str,
    url_path: &str,
    width: f64,
    height: f64,
) -> std::result::Result<bool, String> {
    let focus_on_show = label != "telemetry-hud" && !cfg!(target_os = "windows");
    if let Some(win) = app.get_webview_window(label) {
        let visible = win.is_visible().map_err(|e| e.to_string())?;
        if visible {
            win.hide().map_err(|e| e.to_string())?;
            return Ok(false);
        }
        win.set_always_on_top(true).map_err(|e| e.to_string())?;
        win.set_visible_on_all_workspaces(true)
            .map_err(|e| e.to_string())?;
        win.show().map_err(|e| e.to_string())?;
        if focus_on_show {
            win.set_focus().map_err(|e| e.to_string())?;
        }
        return Ok(true);
    }

    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url_path.into()))
        .title(title)
        .inner_size(width, height)
        .resizable(true)
        .focused(focus_on_show)
        .decorations(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true);

    let win = builder
        .build()
        .map_err(|e| format!("创建悬浮窗失败：{e}"))?;
    win.show().map_err(|e| e.to_string())?;
    if focus_on_show {
        win.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(true)
}

#[tauri::command]
pub async fn toggle_assistant_floating_window(app: AppHandle) -> Result<bool> {
    toggle_floating_window_impl(
        &app,
        "assistant-float",
        "创作工具箱 · 智能助手",
        "index.html?window=assistant",
        388.0,
        560.0,
    )
    .map_err(|e| ApiError::new("window_error", e))
}

#[tauri::command]
pub async fn toggle_telemetry_hud_window(app: AppHandle) -> Result<bool> {
    toggle_floating_window_impl(
        &app,
        "telemetry-hud",
        "创作工具箱 · 设备监测",
        "index.html?window=hud",
        326.0,
        246.0,
    )
    .map_err(|e| ApiError::new("window_error", e))
}

#[tauri::command]
pub async fn set_current_window_always_on_top(
    window: tauri::WebviewWindow,
    pinned: bool,
) -> Result<()> {
    window
        .set_always_on_top(pinned)
        .map_err(|e| ApiError::new("window_error", e))
}

#[tauri::command]
pub async fn hide_current_window(window: tauri::WebviewWindow) -> Result<()> {
    window.hide().map_err(|e| ApiError::new("window_error", e))
}

// ── macOS Safe Storage Cleaner (MIT-clean Rust core-cleaner) ────────────────

#[tauri::command]
pub async fn scan_storage_cleanup(large_file_min_mb: Option<u64>) -> Result<StorageCleanupScan> {
    let min_mb = large_file_min_mb.unwrap_or(100);
    blocking(move || Ok(run_storage_scan(min_mb)?)).await
}

#[tauri::command]
pub async fn execute_storage_cleanup(
    category_ids: Vec<String>,
    large_file_paths: Vec<String>,
    dry_run: Option<bool>,
) -> Result<CleanupExecutionReport> {
    let is_dry = dry_run.unwrap_or(false);
    blocking(move || {
        Ok(run_storage_cleanup(
            &category_ids,
            &large_file_paths,
            is_dry,
        )?)
    })
    .await
}

// ── Keep Awake (macOS caffeinate toggle for long renders/exports) ───────────

impl Drop for AppContext {
    fn drop(&mut self) {
        self.stop_background_workers();
        let _ = self._data_lock.unlock();
    }
}

impl AppContext {
    fn set_idle_worker_running(&self, running: bool) -> Option<u64> {
        let mut current = self.idle_worker_generation.load(Ordering::SeqCst);
        while (current & 1 != 0) != running {
            let next = current.wrapping_add(1);
            match self.idle_worker_generation.compare_exchange_weak(
                current,
                next,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return Some(next),
                Err(actual) => current = actual,
            }
        }
        None
    }

    fn stop_idle_worker(&self) {
        let _ = self.set_idle_worker_running(false);
    }

    pub fn stop_background_workers(&self) {
        self.stop_idle_worker();
        if let Ok(mut fonts) = self.font_activations.lock() {
            *fonts = TempActivationManager::default();
        }
        #[cfg(target_os = "macos")]
        if let Ok(mut guard) = self.keep_awake_child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        #[cfg(target_os = "windows")]
        if let Ok(mut guard) = self.keep_awake_guard.lock() {
            let _ = guard.take();
        }
    }
}

pub fn toggle_keep_awake_state(ctx: &AppContext) -> std::result::Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        let mut guard = ctx
            .keep_awake_child
            .lock()
            .map_err(|_| "状态锁不可用".to_string())?;
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        let pid_str = std::process::id().to_string();
        let child = Command::new("caffeinate")
            .args(["-d", "-i", "-w", &pid_str])
            .spawn()
            .map_err(|e| format!("启动防休眠守护失败：{e}"))?;
        *guard = Some(child);
        Ok(true)
    }
    #[cfg(target_os = "windows")]
    {
        let mut guard = ctx
            .keep_awake_guard
            .lock()
            .map_err(|_| "状态锁不可用".to_string())?;
        if guard.take().is_some() {
            return Ok(false);
        }
        *guard = Some(crate::keep_awake::KeepAwakeGuard::start()?);
        Ok(true)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = ctx;
        Err("防休眠守护当前支持 macOS 与 Windows".to_string())
    }
}

#[tauri::command]
pub async fn toggle_keep_awake(ctx: Context<'_>) -> Result<bool> {
    toggle_keep_awake_state(&ctx).map_err(|e| ApiError::new("runtime_error", e))
}

#[tauri::command]
pub async fn get_keep_awake_status(ctx: Context<'_>) -> Result<bool> {
    #[cfg(target_os = "macos")]
    {
        let mut guard = lock(&ctx.keep_awake_child)?;
        if let Some(child) = guard.as_mut() {
            if matches!(child.try_wait(), Ok(Some(_))) {
                *guard = None;
            }
        }
        Ok(guard.is_some())
    }
    #[cfg(target_os = "windows")]
    {
        Ok(lock(&ctx.keep_awake_guard)?.is_some())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = ctx;
        Ok(false)
    }
}

// ── Designer Utility Toolkit (Clipboard / Shelf / Color / Vision OCR / Maintenance) ──

#[derive(Debug, Clone, Serialize)]
pub struct CleanedUrlResult {
    pub original: String,
    pub cleaned: String,
    pub removed_params: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrashLeftoversReport {
    pub moved_count: usize,
    pub freed_bytes: u64,
}

#[tauri::command]
pub async fn get_clipboard_toolkit(ctx: Context<'_>) -> Result<ClipboardToolkitState> {
    let ctx = Arc::clone(&ctx);
    blocking(move || Ok(lock(&ctx.clipboard)?.clone())).await
}

#[tauri::command]
pub async fn capture_system_clipboard(ctx: Context<'_>) -> Result<ClipboardToolkitState> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let text = read_system_clipboard()?;
        let mut guard = lock(&ctx.clipboard)?;
        let mut next = guard.clone();
        if record_clipboard_text(&mut next, &text) {
            save_clipboard_state(&ctx.data_dir, &next)?;
            *guard = next.clone();
        }
        Ok(next)
    })
    .await
}

#[tauri::command]
pub async fn copy_clipboard_text(
    ctx: Context<'_>,
    text: String,
    record_history: Option<bool>,
) -> Result<ClipboardToolkitState> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        write_system_clipboard(&text)?;
        let mut guard = lock(&ctx.clipboard)?;
        let mut next = guard.clone();
        if record_history.unwrap_or(false) && record_clipboard_text(&mut next, &text) {
            save_clipboard_state(&ctx.data_dir, &next)?;
            *guard = next.clone();
        }
        Ok(next)
    })
    .await
}

#[tauri::command]
pub async fn toggle_clipboard_pin(ctx: Context<'_>, id: String) -> Result<ClipboardToolkitState> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.clipboard)?;
        let mut next = guard.clone();
        let Some(item) = next.history.iter_mut().find(|i| i.id == id) else {
            return Err(ApiError::missing(&id));
        };
        item.pinned = !item.pinned;
        next.history.sort_by_key(|i| !i.pinned);
        save_clipboard_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(next)
    })
    .await
}

#[tauri::command]
pub async fn delete_clipboard_item(ctx: Context<'_>, id: String) -> Result<ClipboardToolkitState> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.clipboard)?;
        let mut next = guard.clone();
        next.history.retain(|i| i.id != id);
        save_clipboard_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(next)
    })
    .await
}

#[tauri::command]
pub async fn clean_url_tracking(
    url: String,
    copy_to_clipboard: Option<bool>,
) -> Result<CleanedUrlResult> {
    blocking(move || {
        let (cleaned, removed_params) = clean_tracking_url(&url)?;
        if copy_to_clipboard.unwrap_or(false) {
            let _ = write_system_clipboard(&cleaned);
        }
        Ok(CleanedUrlResult {
            original: url,
            cleaned,
            removed_params,
        })
    })
    .await
}

#[tauri::command]
pub async fn save_text_snippet(
    ctx: Context<'_>,
    id: Option<String>,
    trigger: String,
    title: String,
    body: String,
) -> Result<ClipboardToolkitState> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.clipboard)?;
        let mut next = guard.clone();
        upsert_snippet(&mut next, id, trigger, title, body)?;
        save_clipboard_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(next)
    })
    .await
}

#[tauri::command]
pub async fn delete_text_snippet(ctx: Context<'_>, id: String) -> Result<ClipboardToolkitState> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.clipboard)?;
        let mut next = guard.clone();
        next.snippets.retain(|s| s.id != id);
        save_clipboard_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(next)
    })
    .await
}

#[tauri::command]
pub async fn get_file_shelf(ctx: Context<'_>) -> Result<Vec<ShelfItemView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let state = lock(&ctx.file_shelf)?.clone();
        Ok(build_shelf_views(&state))
    })
    .await
}

#[tauri::command]
pub async fn add_file_shelf_items(
    ctx: Context<'_>,
    paths: Vec<String>,
) -> Result<Vec<ShelfItemView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.file_shelf)?;
        let mut next = guard.clone();
        add_shelf_paths(&mut next, &paths);
        save_shelf_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(build_shelf_views(&next))
    })
    .await
}

#[tauri::command]
pub async fn remove_file_shelf_item(ctx: Context<'_>, path: String) -> Result<Vec<ShelfItemView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.file_shelf)?;
        let mut next = guard.clone();
        next.items.retain(|i| i.path != path);
        save_shelf_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(build_shelf_views(&next))
    })
    .await
}

#[tauri::command]
pub async fn toggle_file_shelf_pin(ctx: Context<'_>, path: String) -> Result<Vec<ShelfItemView>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.file_shelf)?;
        let mut next = guard.clone();
        let Some(item) = next.items.iter_mut().find(|i| i.path == path) else {
            return Err(ApiError::missing(&path));
        };
        item.pinned = !item.pinned;
        save_shelf_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(build_shelf_views(&next))
    })
    .await
}

#[tauri::command]
pub async fn get_color_swatches(ctx: Context<'_>) -> Result<Vec<ColorSwatch>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || Ok(lock(&ctx.colors)?.swatches.clone())).await
}

#[tauri::command]
pub async fn pick_screen_color(ctx: Context<'_>) -> Result<Vec<ColorSwatch>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let Some(swatch) = pick_screen_color_macos()? else {
            return Ok(lock(&ctx.colors)?.swatches.clone());
        };
        let mut guard = lock(&ctx.colors)?;
        let mut next = guard.clone();
        next.swatches.retain(|s| s.id != swatch.id);
        next.swatches.insert(0, swatch);
        next.swatches.truncate(48);
        save_color_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(next.swatches)
    })
    .await
}

#[tauri::command]
pub async fn add_hex_color_swatch(
    ctx: Context<'_>,
    hex: String,
    label: Option<String>,
) -> Result<Vec<ColorSwatch>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let (r, g, b) = parse_hex_color(&hex)?;
        let swatch = make_swatch(r, g, b, label.as_deref());
        let mut guard = lock(&ctx.colors)?;
        let mut next = guard.clone();
        next.swatches.retain(|s| s.id != swatch.id);
        next.swatches.insert(0, swatch);
        next.swatches.truncate(48);
        save_color_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(next.swatches)
    })
    .await
}

#[tauri::command]
pub async fn delete_color_swatch(ctx: Context<'_>, id: String) -> Result<Vec<ColorSwatch>> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.colors)?;
        let mut next = guard.clone();
        next.swatches.retain(|s| s.id != id);
        save_color_state(&ctx.data_dir, &next)?;
        *guard = next.clone();
        Ok(next.swatches)
    })
    .await
}

#[tauri::command]
pub async fn capture_screen_ocr() -> Result<Option<VisionScanResult>> {
    blocking(move || Ok(capture_screen_and_ocr()?)).await
}

#[tauri::command]
pub async fn recognize_image_ocr(image_path: String) -> Result<VisionScanResult> {
    blocking(move || Ok(recognize_image_with_vision(Path::new(&image_path))?)).await
}

#[tauri::command]
pub async fn scan_app_leftovers() -> Result<Vec<InstalledAppAudit>> {
    blocking(move || Ok(scan_installed_apps_and_leftovers()?)).await
}

#[tauri::command]
pub async fn trash_app_leftover_paths(paths: Vec<String>) -> Result<TrashLeftoversReport> {
    blocking(move || {
        let (moved_count, freed_bytes) = trash_app_leftovers(&paths)?;
        Ok(TrashLeftoversReport {
            moved_count,
            freed_bytes,
        })
    })
    .await
}

#[tauri::command]
pub async fn list_listening_ports_cmd() -> Result<Vec<ListeningPortEntry>> {
    blocking(move || Ok(list_listening_ports()?)).await
}

#[tauri::command]
pub async fn stop_port_process_cmd(pid: u32) -> Result<Vec<ListeningPortEntry>> {
    blocking(move || {
        stop_user_port_process(pid)?;
        std::thread::sleep(Duration::from_millis(180));
        Ok(list_listening_ports()?)
    })
    .await
}

#[tauri::command]
pub async fn check_brew_updates_cmd() -> Result<BrewUpdateReport> {
    blocking(move || Ok(check_brew_updates())).await
}

// ── Online Self-Updater (GitHub Primary -> Baota Server Fallback -> Custom) ─

#[derive(Debug, Clone, Serialize)]
pub struct UpdaterStateView {
    pub current_version: String,
    pub platform_key: String,
    pub platform_label: String,
    pub config: UpdaterConfig,
    pub resolved_sources: Vec<ResolvedSource>,
    pub aip_sync: AipSyncReport,
}

fn build_updater_state_view(ctx: &AppContext, cfg: UpdaterConfig) -> UpdaterStateView {
    let resolved_sources = cfg.resolve_sources();
    let aip_sync = inspect_aip_sync_status(&ctx.resources_dir);
    let platform_key = current_platform_key().to_string();
    let platform_label = platform_display_label(&platform_key).to_string();
    UpdaterStateView {
        current_version: env!("CARGO_PKG_VERSION").to_string(),
        platform_key,
        platform_label,
        config: cfg,
        resolved_sources,
        aip_sync,
    }
}

#[tauri::command]
pub async fn get_updater_state(ctx: Context<'_>) -> Result<UpdaterStateView> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let cfg = lock(&ctx.updater)?.clone();
        Ok(build_updater_state_view(&ctx, cfg))
    })
    .await
}

#[tauri::command]
pub async fn save_updater_config_cmd(
    ctx: Context<'_>,
    update: UpdaterConfigUpdate,
) -> Result<UpdaterStateView> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.updater)?;
        let mut next = guard.clone();
        apply_updater_config_update(&mut next, update)?;
        save_updater_config(&ctx.data_dir, &next)?;
        lock(&ctx.update_session)?.invalidate();
        *guard = next.clone();
        drop(guard);
        Ok(build_updater_state_view(&ctx, next))
    })
    .await
}

#[tauri::command]
pub async fn check_app_update(
    ctx: Context<'_>,
    force: Option<bool>,
    probe_all: Option<bool>,
) -> Result<UpdateCheckReport> {
    let ctx = Arc::clone(&ctx);
    let force_ignore_skipped = force.unwrap_or(false);
    let probe_all_sources = probe_all.unwrap_or(false);
    blocking(move || {
        let (cfg, check_id) = {
            let cfg = lock(&ctx.updater)?;
            let mut session = lock(&ctx.update_session)?;
            session.check_id += 1;
            (cfg.clone(), session.check_id)
        };
        let report = check_for_updates(
            &cfg,
            env!("CARGO_PKG_VERSION"),
            force_ignore_skipped,
            probe_all_sources,
        );
        let mut guard = lock(&ctx.updater)?;
        let mut session = lock(&ctx.update_session)?;
        if session.check_id != check_id {
            return Err(ApiError::new(
                "stale_update",
                "更新设置或检查请求已变化，请使用最新检查结果",
            ));
        }
        let mut next = guard.clone();
        next.last_checked_at = Some(report.checked_at.clone());
        save_updater_config(&ctx.data_dir, &next)?;
        *guard = next;
        session.set_checked(CheckedUpdate::from_report(&report));
        Ok(report)
    })
    .await
}

#[tauri::command]
pub async fn skip_update_version(
    ctx: Context<'_>,
    version: Option<String>,
) -> Result<UpdaterStateView> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        let mut guard = lock(&ctx.updater)?;
        let mut next = guard.clone();
        next.skipped_version = version
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        save_updater_config(&ctx.data_dir, &next)?;
        lock(&ctx.update_session)?.invalidate();
        *guard = next.clone();
        drop(guard);
        Ok(build_updater_state_view(&ctx, next))
    })
    .await
}

#[tauri::command]
pub async fn download_app_update<R: tauri::Runtime>(
    app: AppHandle<R>,
    ctx: Context<'_>,
    version: String,
    urls: Vec<String>,
    expected_sha256: String,
    package_kind: Option<UpdatePackageKind>,
) -> Result<StagedUpdatePackage> {
    let ctx = Arc::clone(&ctx);
    let (checked, cancel_flag) = {
        let mut session = lock(&ctx.update_session)?;
        if session.active.is_some() || session.restarting {
            return Err(ApiError::new("busy", "更新任务正在执行"));
        }
        let checked = session
            .checked
            .as_ref()
            .filter(|c| c.matches_request(&version, &urls, &expected_sha256, package_kind))
            .cloned()
            .ok_or_else(|| ApiError::new("stale_update", "请先检查更新并使用清单中列出的安装包"))?;
        let cancel = Arc::new(AtomicBool::new(false));
        session.active = Some(cancel.clone());
        (checked, cancel)
    };

    blocking(move || {
        let result = (|| -> Result<ReadyUpdate> {
            let root = ctx.data_dir.join("updates/staging");
            fs::create_dir_all(&root).map_err(UpdaterError::Io)?;
            let dir = private_staging_dir(&root).map_err(UpdaterError::Io)?;
            let (archive_path, matched_url, size_bytes) = download_and_verify_archive(
                &checked.asset.candidate_urls(),
                &checked.asset.sha256,
                dir.path(),
                &cancel_flag,
                |progress| {
                    let _ = app.emit("updater://progress", progress);
                },
            )?;
            if checked
                .asset
                .size_bytes
                .is_some_and(|size| size != size_bytes)
            {
                return Err(UpdaterError::IntegrityMismatch("安装包长度与清单不符".into()).into());
            }
            let inferred_kind = checked.asset.inferred_kind();
            let _ = app.emit(
                "updater://progress",
                UpdateDownloadProgress {
                    phase: "extracting".to_string(),
                    source_url: matched_url.clone(),
                    downloaded_bytes: size_bytes,
                    total_bytes: Some(size_bytes),
                    percent: 100,
                    speed_bps: 0,
                    message: "校验通过，正在准备平台安装包...".to_string(),
                },
            );

            let staged_app =
                prepare_staged_update(&archive_path, &dir.path().join("extracted"), inferred_kind)?;
            if inferred_kind == UpdatePackageKind::AppTarGz {
                validate_macos_version(&staged_app, &checked.version)?;
            }
            let package = StagedUpdatePackage {
                version: checked.version.clone(),
                archive_path: archive_path.display().to_string(),
                staged_app_path: staged_app.display().to_string(),
                sha256: checked.asset.sha256.clone(),
                source_url: matched_url,
                size_bytes,
            };
            Ok(ReadyUpdate {
                dir,
                package,
                kind: inferred_kind,
            })
        })();
        let mut session = lock(&ctx.update_session)?;
        session.active = None;
        if cancel_flag.load(Ordering::Relaxed) || session.checked.as_ref() != Some(&checked) {
            return Err(UpdaterError::Cancelled.into());
        }
        let ready = result?;
        let package = ready.package.clone();
        session.ready = Some(ready);
        drop(session);
        let _ = app.emit(
            "updater://progress",
            UpdateDownloadProgress {
                phase: "ready".into(),
                source_url: package.source_url.clone(),
                downloaded_bytes: package.size_bytes,
                total_bytes: Some(package.size_bytes),
                percent: 100,
                speed_bps: 0,
                message: "新版本已就绪".into(),
            },
        );
        Ok(package)
    })
    .await
}

#[tauri::command]
pub async fn cancel_app_update_download(ctx: Context<'_>) -> Result<()> {
    if let Some(cancel) = &lock(&ctx.update_session)?.active {
        cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub async fn apply_app_update_and_restart<R: tauri::Runtime>(
    app: AppHandle<R>,
    ctx: Context<'_>,
    staged_app_path: String,
) -> Result<ApplyUpdateReceipt> {
    if !lock(&ctx.tasks)?.is_empty() || !lock(&ctx.assistant_streams)?.is_empty() {
        return Err(ApiError::new(
            "busy",
            "当前有正在执行的插件任务或 AI 对话，请待完成后再重启应用更新",
        ));
    }

    let ctx = Arc::clone(&ctx);
    let receipt = blocking(move || {
        let mut session = lock(&ctx.update_session)?;
        if session.active.is_some() || session.restarting {
            return Err(ApiError::new("busy", "更新任务正在执行"));
        }
        let ready = session
            .ready
            .as_ref()
            .filter(|r| r.package.staged_app_path == staged_app_path)
            .ok_or_else(|| ApiError::new("stale_update", "请重新下载已检查的安装包"))?;
        // Reconstruct from a fresh hash-verified copy. The UI-visible extracted tree is never used as installer input.
        let work = private_staging_dir(ready.dir.path()).map_err(UpdaterError::Io)?;
        let archive = File::open(&ready.package.archive_path).map_err(UpdaterError::Io)?;
        let target = StreamVerifyTarget {
            total_bytes: Some(ready.package.size_bytes),
            source_url: &ready.package.source_url,
            source_hint: "暂存目录",
            expected_sha256: &ready.package.sha256,
            dest_dir: work.path(),
            part_name: "apply.part",
        };
        let (verified, _) =
            stream_and_verify_reader(archive, &target, &AtomicBool::new(false), |_| {})?;
        let installer =
            prepare_staged_update(&verified, &work.path().join("extracted"), ready.kind)?;
        if ready.kind == UpdatePackageKind::AppTarGz {
            validate_macos_version(&installer, &ready.package.version)?;
        }
        let mut receipt = apply_platform_staged_update(&installer)?;
        if receipt.should_exit_app {
            #[cfg(target_os = "windows")]
            {
                let _ = work.keep();
                if let Some(ready) = session.ready.take() {
                    let _ = ready.dir.keep();
                }
            }
            session.restarting = true;
        } else {
            receipt.staged_app_path = staged_app_path;
        }
        Ok(receipt)
    })
    .await?;

    if receipt.should_exit_app {
        let app_handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(260));
            app_handle.exit(0);
        });
    }
    Ok(receipt)
}

#[tauri::command]
pub async fn check_aip_sync_status(ctx: Context<'_>) -> Result<AipSyncReport> {
    let ctx = Arc::clone(&ctx);
    blocking(move || Ok(inspect_aip_sync_status(&ctx.resources_dir))).await
}

// ── One-Click Illustrator .aip Deployment ───────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct IllustratorHostInfo {
    pub app_name: String,
    pub plugins_dir: String,
    pub installed: bool,
    pub installed_plugin_path: String,
}

#[tauri::command]
pub async fn detect_illustrator_hosts() -> Result<Vec<IllustratorHostInfo>> {
    blocking(move || {
        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut hosts: Vec<IllustratorHostInfo> = Vec::new();
        #[cfg(target_os = "macos")]
        {
            if let Ok(entries) = fs::read_dir("/Applications") {
                for entry in entries.filter_map(std::result::Result::ok) {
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
                    let target = plugins_dir.join("CTTextRecovery.aip");
                    hosts.push(IllustratorHostInfo {
                        app_name: name,
                        plugins_dir: plugins_dir.display().to_string(),
                        installed: target.exists(),
                        installed_plugin_path: target.display().to_string(),
                    });
                }
            }
            hosts.sort_by(|a, b| b.app_name.cmp(&a.app_name));
        }
        Ok(hosts)
    })
    .await
}

#[cfg(target_os = "macos")]
fn locate_built_aip_source(resources_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        resources_dir.join("native-extensions/illustrator-aip/CTTextRecovery.aip"),
        resources_dir.join("native-extensions/illustrator-aip/build/products/CTTextRecovery.aip"),
    ];
    candidates.into_iter().find(|c| {
        c.join("Contents/MacOS/CTTextRecovery").is_file()
            && c.join("Contents/Resources/CTTextRecovery.rsrc").is_file()
    })
}

#[cfg(target_os = "macos")]
fn verified_illustrator_plugins_dir(apps: &Path, input: &Path) -> Result<PathBuf> {
    let path = input.canonicalize().map_err(UpdaterError::Io)?;
    let invalid = || {
        ApiError::new(
            "invalid_input",
            "目标须为本机 Illustrator 安装目录下的插件文件夹",
        )
    };
    let host = path.parent().ok_or_else(invalid)?;
    if host.parent() != Some(apps)
        || !path.is_dir()
        || !matches!(
            path.file_name().and_then(|s| s.to_str()),
            Some("Plug-ins" | "Plug-ins.localized")
        )
        || !host
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with("Adobe Illustrator"))
    {
        return Err(invalid());
    }
    let identified = fs::read_dir(host)
        .map_err(UpdaterError::Io)?
        .flatten()
        .any(|entry| {
            let app = entry.path();
            app.extension().is_some_and(|ext| ext == "app")
                && entry.file_type().is_ok_and(|t| t.is_dir())
                && plist::Value::from_file(app.join("Contents/Info.plist"))
                    .ok()
                    .and_then(|v| {
                        v.as_dictionary()?
                            .get("CFBundleIdentifier")?
                            .as_string()
                            .map(str::to_owned)
                    })
                    .is_some_and(|id| id.eq_ignore_ascii_case("com.adobe.illustrator"))
        });
    if !identified {
        return Err(invalid());
    }
    Ok(path)
}

#[cfg(target_os = "macos")]
const AIP_INSTALL_SCRIPT: &str = r#"set -eu
src=$1
dir=$2
dst="$dir/CTTextRecovery.aip"
work=$(/usr/bin/mktemp -d "$dir/.ct-aip-XXXXXXXX")
# Preserve the backup if restoring it fails.
trap 'if [ ! -e "$work/old" ] && [ ! -L "$work/old" ]; then /bin/rm -rf "$work"; fi' EXIT
/usr/bin/ditto "$src" "$work/new"
/usr/bin/codesign --verify --deep --strict "$work/new"
/usr/sbin/chown -Rh root:wheel "$work/new"
/bin/chmod -R a+rX "$work/new"
if [ -e "$dst" ] || [ -L "$dst" ]; then /bin/mv "$dst" "$work/old"; fi
if /bin/mv "$work/new" "$dst"; then
    /bin/rm -rf "$work/old"
else
    if [ -e "$work/old" ] || [ -L "$work/old" ]; then /bin/mv "$work/old" "$dst"; fi
    exit 1
fi"#;

#[tauri::command]
pub async fn install_aip_plugin(ctx: Context<'_>, plugins_dir: String) -> Result<AipBridgeStatus> {
    let ctx = Arc::clone(&ctx);
    blocking(move || {
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (&ctx, plugins_dir);
            Err(ApiError::new(
                "unsupported_platform",
                "当前一键部署仅支持 macOS Adobe Illustrator",
            ))
        }

        #[cfg(target_os = "macos")]
        {
            let target_dir = verified_illustrator_plugins_dir(Path::new("/Applications"), Path::new(&plugins_dir))?;
            let Some(source_aip) = locate_built_aip_source(&ctx.resources_dir) else {
                return Err(ApiError::new(
                    "not_found",
                    "未找到预构建的 CTTextRecovery.aip，请先运行原生构建脚本",
                ));
            };

            use std::os::unix::fs::PermissionsExt;
            let stage = tempfile::Builder::new().permissions(fs::Permissions::from_mode(0o700))
                .tempdir_in("/private/tmp").map_err(UpdaterError::Io)?;
            let stage_path = stage.path().join("CTTextRecovery.aip");
            let ditto_stage = Command::new("/usr/bin/ditto").arg(&source_aip).arg(&stage_path).status().map_err(UpdaterError::Io)?;
            if !ditto_stage.success() { return Err(ApiError::new("io_error", "无法暂存 CTTextRecovery.aip")); }
            let script = r#"on run argv
                do shell script ("/bin/sh -c " & quoted form of (item 1 of argv) & " ct-install " & quoted form of (item 2 of argv) & " " & quoted form of (item 3 of argv)) with administrator privileges
            end run"#;
            let output = Command::new("/usr/bin/osascript").args(["-e", script, AIP_INSTALL_SCRIPT])
                .arg(stage_path).arg(target_dir).output().map_err(UpdaterError::Io)?;
            if !output.status.success() {
                let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(ApiError::new(
                    "permission_denied",
                    if err_msg.is_empty() {
                        "用户取消了管理员授权或安装失败".to_string()
                    } else {
                        format!("部署失败：{err_msg}")
                    },
                ));
            }

            let index_path = font_glyph_index_path(&ctx.data_dir);
            let (exists, generated_at, indexed_count, uninstalled_count) =
                if let Ok(bytes) = fs::read(&index_path) {
                    if let Ok(doc) = serde_json::from_slice::<GlyphIndexDocument>(&bytes) {
                        let uninstalled = doc
                            .fonts
                            .iter()
                            .filter(|f| f.source == FontSource::LocalFolder && !f.activated)
                            .count();
                        (true, Some(doc.generated_at), doc.fonts.len(), uninstalled)
                    } else {
                        (true, None, 0, 0)
                    }
                } else {
                    (false, None, 0, 0)
                };
            let active_temp_font_count = lock(&ctx.font_activations)?.active_ids().len();
            let detected_plugin_paths = detect_installed_aip_bundles();
            let workspace_parent = ctx.resources_dir.parent().unwrap_or(&ctx.resources_dir);
            let sdk_present_in_workspace = workspace_parent
                .join(".runtime")
                .join("illustrator-sdk-2026")
                .join("illustratorapi")
                .is_dir();
            let engine_source_dir = ctx
                .resources_dir
                .join("native-extensions")
                .join("illustrator-aip")
                .display()
                .to_string();
            let bridge_dir = ctx.data_dir.join("bridges");
            let plugin_startup = fs::read(bridge_dir.join("aip-startup.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<AipStartupStatus>(&bytes).ok());
            let last_scan = fs::read(bridge_dir.join("last-illustrator-scan.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<AipLastScanReport>(&bytes).ok());

            Ok(AipBridgeStatus {
                glyph_index_path: index_path.display().to_string(),
                glyph_index_exists: exists,
                glyph_index_generated_at: generated_at,
                indexed_font_count: indexed_count,
                uninstalled_local_font_count: uninstalled_count,
                active_temp_font_count,
                plugin_bundle_detected: !detected_plugin_paths.is_empty(),
                detected_plugin_paths,
                sdk_present_in_workspace,
                engine_source_dir,
                plugin_startup,
                last_scan,
            })
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    pub(super) fn resources() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap()
            .to_owned()
    }
    fn setup(path: &Path) -> Arc<AppContext> {
        Arc::new(AppContext::initialize(path.to_owned(), resources()).unwrap())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn aip_deployment_resolves_the_adobe_host_and_exact_plugins_directory() {
        let tmp = tempdir().unwrap();
        let apps = tmp.path().canonicalize().unwrap();
        let host = apps.join("Adobe Illustrator 2026");
        let contents = host.join("Adobe Illustrator.app/Contents");
        let plugins = host.join("Plug-ins.localized");
        fs::create_dir_all(&contents).unwrap();
        fs::create_dir(&plugins).unwrap();
        assert!(verified_illustrator_plugins_dir(&apps, &plugins).is_err());
        let plist = b"<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.adobe.illustrator</string></dict></plist>";
        fs::write(contents.join("Info.plist"), plist).unwrap();
        assert_eq!(
            verified_illustrator_plugins_dir(&apps, &plugins).unwrap(),
            plugins
        );
        assert!(verified_illustrator_plugins_dir(&apps, &contents).is_err());
    }

    #[test]
    fn update_download_uses_the_checked_tuple_and_invalidates_active_work() {
        let url = "https://example.org/release.tar.gz".to_owned();
        let hash = "ab".repeat(32);
        let checked = CheckedUpdate {
            version: "2.1.0".into(),
            asset: PlatformAsset {
                url: url.clone(),
                mirrors: vec![url.clone()],
                sha256: hash.clone(),
                size_bytes: None,
                package_kind: None,
            },
        };
        let urls = [url.clone(), url];
        assert!(checked.matches_request("2.1.0", &urls, &hash, None));
        assert!(!checked.matches_request("2.0.0", &urls, &hash, None));
        assert!(!checked.matches_request("2.1.0", &[], &hash, None));
        assert!(!checked.matches_request("2.1.0", &urls, &"00".repeat(32), None));
        assert!(!checked.matches_request("2.1.0", &urls, &hash, Some(UpdatePackageKind::Msi)));
        let cancel = Arc::new(AtomicBool::new(false));
        let mut session = UpdateSession {
            checked: Some(checked),
            active: Some(cancel.clone()),
            ..Default::default()
        };
        session.invalidate();
        assert!(cancel.load(Ordering::Relaxed));
        assert!(session.checked.is_none());
    }

    #[test]
    fn startup_reports_both_recoveries_and_rejects_another_writer() {
        let dir = tempdir().unwrap();
        for name in [core_plugin::state::STATE_FILE_NAME, RUNTIMES_STATE_FILE] {
            fs::write(dir.path().join(name), b"broken").unwrap();
        }
        let ctx = setup(dir.path());
        assert_eq!(ctx.recovery_backups.len(), 2);
        assert_eq!(lock(&ctx.plugins).unwrap().registry.plugins.len(), 4);
        assert!(AppContext::initialize(dir.path().into(), resources()).is_err());
        drop(ctx);
        assert!(setup(dir.path()).recovery_backups.is_empty());
    }

    #[test]
    fn failed_save_leaves_memory_and_registry_unchanged() {
        let dir = tempdir().unwrap();
        let ctx = setup(dir.path());
        fs::create_dir(dir.path().join(core_plugin::state::STATE_FILE_NAME)).unwrap();
        let id = "image-inspector";
        let err = ctx
            .update_plugin(id, |_, state| {
                state.set_enabled(id, false);
                Ok(())
            })
            .unwrap_err();
        assert_eq!(err.code, "state_io");
        let store = lock(&ctx.plugins).unwrap();
        assert!(store.state.plugins.is_empty());
        assert!(store.registry.get(id).unwrap().enabled);
    }

    #[test]
    fn parallel_edits_survive_restart() {
        let dir = tempdir().unwrap();
        let ctx = setup(dir.path());
        std::thread::scope(|scope| {
            for id in ["image-inspector", "vtracer-svg", "image-batch-convert"] {
                let ctx = &ctx;
                scope.spawn(move || {
                    ctx.update_plugin(id, |_, s| {
                        s.set_enabled(id, false);
                        Ok(())
                    })
                    .unwrap()
                });
            }
        });
        drop(ctx);
        let ctx = setup(dir.path());
        assert!(lock(&ctx.plugins)
            .unwrap()
            .registry
            .plugins
            .iter()
            .all(|r| !r.enabled));
    }

    #[test]
    fn task_limit_and_cleanup_apply_on_error() {
        let dir = tempdir().unwrap();
        let ctx = setup(dir.path());
        let first = TaskRegistration::start(ctx.clone(), Some("task-a".into()), None).unwrap();
        assert!(TaskRegistration::start(ctx.clone(), Some("task-a".into()), None).is_err());
        let _second = TaskRegistration::start(ctx.clone(), None, None).unwrap();
        assert!(TaskRegistration::start(ctx.clone(), None, None).is_err());
        drop(first);
        assert!(TaskRegistration::start(ctx, None, None).is_ok());
    }

    #[test]
    fn opens_known_directories_only() {
        let dir = tempdir().unwrap();
        let ctx = setup(dir.path());
        assert!(ctx.openable_dir(&ctx.runtimes_dir).is_ok());
        assert!(ctx.openable_dir(dir.path()).is_err());
        assert!(ctx.openable_dir(&dir.path().join(".desktop.lock")).is_err());
        let output = tempdir().unwrap();
        lock(&ctx.output_dirs)
            .unwrap()
            .insert(output.path().canonicalize().unwrap());
        assert!(ctx.openable_dir(output.path()).is_ok());
    }

    #[test]
    fn packaged_resources_take_priority() {
        let dir = tempdir().unwrap();
        fs::create_dir(dir.path().join("plugins")).unwrap();
        fs::create_dir(dir.path().join("registry")).unwrap();
        for name in ["external-tools.json", "plugins-index.json"] {
            fs::write(dir.path().join("registry").join(name), "{}").unwrap();
        }
        assert_eq!(resource_root(dir.path()).unwrap(), dir.path());
    }
}

#[cfg(test)]
mod ipc_tests {
    use super::*;
    use serde_json::json;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
    use tauri::webview::InvokeRequest;

    fn mock_ipc_url() -> tauri::Url {
        #[cfg(target_os = "windows")]
        let raw = "http://tauri.localhost";
        #[cfg(not(target_os = "windows"))]
        let raw = "tauri://localhost";
        raw.parse().unwrap()
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires loopback and a built release archive in CT_REVIEW_ARCHIVE"]
    fn invoke_update_from_local_manifest_through_verified_dev_apply() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        let archive =
            PathBuf::from(std::env::var_os("CT_REVIEW_ARCHIVE").expect("provide release archive"));
        let sha = core_updater::aip_sync::sha256_file(&archive).unwrap();
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let url = format!("{base}/asset");
        // The fixture is a real release archive. Simulate a client on the immediately preceding version.
        let manifest = json!({"schema_version":1,"version":env!("CARGO_PKG_VERSION"),"platforms":{
            current_platform_key(): {"url":url,"sha256":sha,"size_bytes":fs::metadata(&archive).unwrap().len()}
        }});
        let body = manifest.to_string();
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut socket, _) = server.accept().unwrap();
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                        break;
                    }
                }
                if request.starts_with("GET /latest ") {
                    write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .unwrap();
                } else {
                    assert!(request.starts_with("GET /asset "));
                    let mut file = File::open(&archive).unwrap();
                    write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        file.metadata().unwrap().len()
                    )
                    .unwrap();
                    std::io::copy(&mut file, &mut socket).unwrap();
                }
            }
        });
        let tmp = tempfile::tempdir().unwrap();
        let ctx =
            Arc::new(AppContext::initialize(tmp.path().into(), super::tests::resources()).unwrap());
        let cfg = UpdaterConfig {
            source_mode: core_updater::config::UpdateSourceMode::Custom,
            custom_manifest_url: format!("{base}/latest"),
            ..Default::default()
        };
        let report = check_for_updates(&cfg, "1.9.9", false, false);
        lock(&ctx.update_session)
            .unwrap()
            .set_checked(CheckedUpdate::from_report(&report));
        let app = mock_builder()
            .manage(ctx)
            .invoke_handler(tauri::generate_handler![
                download_app_update,
                apply_app_update_and_restart
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };
        assert!(invoke(
            "download_app_update",
            json!({"version":"1.0.0","urls":[url],"expectedSha256":sha})
        )
        .is_err());
        let package = invoke(
            "download_app_update",
            json!({"version":env!("CARGO_PKG_VERSION"),"urls":[url],"expectedSha256":sha}),
        )
        .unwrap();
        let path = package["staged_app_path"].as_str().unwrap();
        assert!(invoke(
            "apply_app_update_and_restart",
            json!({"stagedAppPath":tmp.path()})
        )
        .is_err());
        // Apply rebuilds the tree from the verified archive even when the preview has been changed.
        fs::write(
            Path::new(path).join("Contents/Info.plist"),
            b"changed preview",
        )
        .unwrap();
        let receipt = invoke(
            "apply_app_update_and_restart",
            json!({"stagedAppPath":path}),
        )
        .unwrap();
        assert_eq!(receipt["dev_mode_staged"], true);
        assert_eq!(receipt["should_exit_app"], false);
        fs::write(
            package["archive_path"].as_str().unwrap(),
            b"changed archive",
        )
        .unwrap();
        assert!(invoke(
            "apply_app_update_and_restart",
            json!({"stagedAppPath":path})
        )
        .is_err());
        worker.join().unwrap();
    }

    #[test]
    fn invoke_runs_builtin_with_legacy_arguments_and_returns_structured_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![
                list_plugins,
                set_plugin_enabled,
                run_plugin_action
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };
        assert_eq!(
            invoke("list_plugins", json!({})).unwrap()["plugins"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/32x32.png");
        let args = json!({"pluginId":"image-inspector","inputFiles":[path],"configOverride":null});
        assert_eq!(
            invoke("run_plugin_action", args.clone()).unwrap()["succeeded"],
            1
        );
        invoke(
            "set_plugin_enabled",
            json!({"pluginId":"image-inspector","enabled":false}),
        )
        .unwrap();
        assert_eq!(
            invoke("run_plugin_action", args).unwrap_err()["code"],
            "plugin_disabled"
        );
    }

    #[cfg(unix)]
    #[test]
    fn invoke_launcher_profiles_and_hook_approval_roundtrip() {
        use core_launcher::{AppTargetKind, HookSpec, LinkedAccountTool, SCHEMA_VERSION_V1};
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let hook_path = tmp.path().join("ipc-hook.sh");
        let target_path = tmp.path().join("ipc-target.sh");
        let out_marker = tmp.path().join("ipc-tz.txt");

        fs::write(&hook_path, "#!/bin/sh\nexit 0\n").unwrap();
        fs::write(
            &target_path,
            format!(
                "#!/bin/sh\nprintf '%s' \"$TZ\" > \"{}\"\n",
                out_marker.display()
            ),
        )
        .unwrap();
        for p in [&hook_path, &target_path] {
            let mut perms = fs::metadata(p).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(p, perms).unwrap();
        }

        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![
                list_launch_profiles,
                save_launch_profile,
                delete_launch_profile,
                preflight_launch_profile,
                execute_launch_profile
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };

        let profile = LauncherProfile {
            schema_version: SCHEMA_VERSION_V1,
            id: "ipc-codex".into(),
            name: "IPC 启动测试".into(),
            target: target_path.to_string_lossy().to_string(),
            app_kind: AppTargetKind::Cli,
            args: vec![],
            working_dir: None,
            timezone: "America/Los_Angeles".into(),
            locale: None,
            proxy_url: None,
            isolated_data_dir: None,
            env_overrides: BTreeMap::new(),
            linked_tool: LinkedAccountTool::None,
            linked_profile_ref: None,
            hook: Some(HookSpec {
                executable: hook_path.to_string_lossy().to_string(),
                args: vec![],
                timeout_secs: 5,
            }),
            notes: None,
        };

        let saved = invoke("save_launch_profile", json!({ "profile": profile }))
            .unwrap()
            .as_array()
            .unwrap()
            .len();
        assert_eq!(saved, 1);

        let listed = invoke("list_launch_profiles", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .len();
        assert_eq!(listed, 1);

        let err = invoke(
            "execute_launch_profile",
            json!({ "profileId": "ipc-codex", "approveHookFingerprint": null }),
        )
        .unwrap_err();
        assert_eq!(err["code"], "hook_approval_required");
        let fp = err["detail"].as_str().unwrap().to_string();

        let plan = invoke("preflight_launch_profile", json!({ "profile": profile })).unwrap();
        assert_eq!(plan["hook_check"]["fingerprint"], fp);

        let receipt = invoke(
            "execute_launch_profile",
            json!({ "profileId": "ipc-codex", "approveHookFingerprint": fp }),
        )
        .unwrap();
        assert_eq!(receipt["hook_executed"], true);

        let mut observed = String::new();
        for _ in 0..40 {
            if let Ok(text) = fs::read_to_string(&out_marker) {
                if !text.is_empty() {
                    observed = text;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(observed, "America/Los_Angeles");

        let remaining = invoke("delete_launch_profile", json!({ "profileId": "ipc-codex" }))
            .unwrap()
            .as_array()
            .unwrap()
            .len();
        assert_eq!(remaining, 0);
    }

    #[test]
    fn invoke_system_autosave_fonts_and_assistant_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let fonts_dir = tmp.path().join("local-fonts");
        let poster = tmp.path().join("核验 测试.ai");
        fs::create_dir_all(&fonts_dir).unwrap();
        fs::write(fonts_dir.join("EditorialSans-Bold.otf"), b"stub-font").unwrap();
        fs::write(&poster, b"temporary poster").unwrap();

        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let mut ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        ctx.autosave_index_path = tmp.path().join("index.json");
        fs::write(
            &ctx.autosave_index_path,
            serde_json::to_vec(&json!({
                "schema": 1,
                "documents": [{
                    "path": poster,
                    "status": "updated",
                    "recordedAt": 1234.0
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        save_autosave_guard_bridge_config(&ctx.data_dir, false, 10, true).unwrap();
        fs::write(
            ctx.bridges_dir.join("aip-autosave-heartbeat.json"),
            br#"{"last_tick_ts":1234,"save_count":2}"#,
        )
        .unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![
                get_system_health,
                get_activity_dashboard,
                sample_creative_activity,
                save_rest_reminder_settings,
                record_rest_break,
                get_autosave_status,
                mark_autosave_reopen_verified,
                get_font_shelf,
                add_font_folder,
                remove_font_folder,
                create_font_group,
                update_font_metadata,
                export_font_glyph_index,
                get_aip_bridge_status,
                get_assistant_config,
                save_assistant_config,
                search_assistant_docs,
                ask_assistant
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };

        // 1. System Health & Creative Activity
        let health = invoke("get_system_health", json!({})).unwrap();
        assert!(health["cpu_cores"].as_u64().unwrap() >= 1);

        let sampled = invoke(
            "sample_creative_activity",
            json!({ "deltaSeconds": 120, "toolboxActive": true }),
        )
        .unwrap();
        assert!(sampled["today_total_seconds"].as_u64().unwrap() >= 120);

        let updated_rest = invoke(
            "save_rest_reminder_settings",
            json!({ "enabled": true, "intervalMinutes": 30 }),
        )
        .unwrap();
        assert_eq!(updated_rest["rest_reminder"]["interval_minutes"], 30);

        let rested = invoke("record_rest_break", json!({})).unwrap();
        assert_eq!(rested["rest_reminder"]["continuous_minutes"], 0);

        // 2. Autosave Guard
        let autosave = invoke("get_autosave_status", json!({})).unwrap();
        let mtime = autosave["documents"][0]["disk_modified_at"]
            .as_f64()
            .unwrap();
        let stale = invoke(
            "mark_autosave_reopen_verified",
            json!({ "docPath": poster, "observedMtime": mtime - 60.0, "verified": true }),
        )
        .unwrap_err();
        assert_eq!(stale["code"], "stale_evidence");
        let verified = invoke(
            "mark_autosave_reopen_verified",
            json!({ "docPath": poster, "observedMtime": mtime, "verified": true }),
        )
        .unwrap();
        assert_eq!(verified["documents"][0]["evidence_level"], 3);
        assert_eq!(verified["guard_config"]["interval_minutes"], 10);
        assert_eq!(verified["plugin_heartbeat"]["save_count"], 2);

        // 3. Font Shelf & .aip Bridge
        let added = invoke(
            "add_font_folder",
            json!({ "folderPath": fonts_dir.to_string_lossy() }),
        )
        .unwrap();
        assert_eq!(added["local_folders"].as_array().unwrap().len(), 1);
        let local_font_id = added["fonts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["source"] == "local_folder")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        let with_group = invoke("create_font_group", json!({ "name": "品牌专用" })).unwrap();
        let group_id = with_group["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["name"] == "品牌专用")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        let with_meta = invoke(
            "update_font_metadata",
            json!({
                "fontId": local_font_id,
                "licenseTag": "free_commercial",
                "groupIds": [group_id],
                "notes": "可用于商业海报"
            }),
        )
        .unwrap();
        let updated_font = with_meta["fonts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == local_font_id)
            .unwrap();
        assert_eq!(updated_font["license_tag"], "free_commercial");

        let exported = invoke(
            "export_font_glyph_index",
            json!({ "includeSystemFonts": false }),
        )
        .unwrap();
        assert_eq!(exported["fonts"].as_array().unwrap().len(), 1);

        // Simulate plugin bridge reports written by CTTextRecovery.aip
        let bridge_dir = tmp.path().join("bridges");
        fs::create_dir_all(&bridge_dir).unwrap();
        fs::write(
            bridge_dir.join("aip-startup.json"),
            r#"{"plugin":"CTTextRecovery","version":"2.0.0","startup_err":0,"timestamp":1765070000}"#,
        )
        .unwrap();
        fs::write(
            bridge_dir.join("last-illustrator-scan.json"),
            r#"{"timestamp":1765070010,"selected_paths":6,"clustered_glyph_cells":2,"evaluated_fonts":12,"ocr_ok":true,"recognized_text":"设计","ocr_confidence":0.96,"estimated_font_size_pt":36.0,"written_back":true,"applied_font":"PingFang SC Semibold","backup_layer":"CT_Outlines_Backup","candidates":[{"font_id":"f1","family":"PingFang SC","style":"Semibold","postscript_name":"PingFangSC-Semibold","score":0.91,"confidence":"high","requires_temp_activation":false,"ambiguous_top2":false}]}"#,
        )
        .unwrap();

        let bridge = invoke("get_aip_bridge_status", json!({})).unwrap();
        assert_eq!(bridge["glyph_index_exists"], true);
        assert_eq!(bridge["indexed_font_count"], 1);
        assert_eq!(bridge["uninstalled_local_font_count"], 1);
        assert_eq!(bridge["plugin_startup"]["startup_err"], 0);
        assert_eq!(bridge["last_scan"]["recognized_text"], "设计");
        assert_eq!(bridge["last_scan"]["written_back"], true);

        // 4. BYOK Assistant Config & Local Doc Harness
        let cfg = invoke("get_assistant_config", json!({})).unwrap();
        assert_eq!(cfg["has_api_key"], false);

        let err = invoke(
            "ask_assistant",
            json!({ "message": "怎么用自动保存？", "history": [] }),
        )
        .unwrap_err();
        assert_eq!(err["code"], "missing_api_key");

        let saved_cfg = invoke(
            "save_assistant_config",
            json!({
                "update": {
                    "provider_preset": "deepseek",
                    "base_url": "https://api.deepseek.com/v1",
                    "model": "deepseek-chat",
                    "api_key": "sk-test-key-4321",
                    "include_local_docs": true,
                    "system_prompt_extra": ""
                }
            }),
        )
        .unwrap();
        assert_eq!(saved_cfg["has_api_key"], true);
        assert_eq!(saved_cfg["api_key_masked"], "sk-••••4321");

        let hits = invoke(
            "search_assistant_docs",
            json!({ "query": "Illustrator 转曲 字体", "limit": 4 }),
        )
        .unwrap();
        assert!(!hits.as_array().unwrap().is_empty());
    }

    #[test]
    fn invoke_toolkit_clipboard_shelf_and_color_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let sample_file = tmp.path().join("brief.txt");
        fs::write(&sample_file, b"brand brief").unwrap();

        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![
                get_keep_awake_status,
                get_clipboard_toolkit,
                clean_url_tracking,
                save_text_snippet,
                delete_text_snippet,
                get_file_shelf,
                add_file_shelf_items,
                toggle_file_shelf_pin,
                remove_file_shelf_item,
                get_color_swatches,
                add_hex_color_swatch,
                delete_color_swatch
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };

        assert_eq!(invoke("get_keep_awake_status", json!({})).unwrap(), false);

        // Clean URL
        let cleaned = invoke(
            "clean_url_tracking",
            json!({ "url": "https://example.com/item?id=99&utm_source=x&spm=1.2", "copyToClipboard": false }),
        )
        .unwrap();
        assert_eq!(cleaned["cleaned"], "https://example.com/item?id=99");
        assert_eq!(cleaned["removed_params"], 2);

        // Snippets
        let initial_clip = invoke("get_clipboard_toolkit", json!({})).unwrap();
        assert!(initial_clip["snippets"].as_array().unwrap().len() >= 3);
        let saved = invoke(
            "save_text_snippet",
            json!({ "id": "snip-custom", "trigger": ";cmyk", "title": "CMYK 标准", "body": "ISO Coated v2" }),
        )
        .unwrap();
        assert!(saved["snippets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == "snip-custom"));
        let after_del = invoke("delete_text_snippet", json!({ "id": "snip-custom" })).unwrap();
        assert!(!after_del["snippets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == "snip-custom"));

        // File Shelf
        let shelf_added = invoke(
            "add_file_shelf_items",
            json!({ "paths": [sample_file.to_string_lossy()] }),
        )
        .unwrap();
        assert_eq!(shelf_added.as_array().unwrap().len(), 1);
        let norm_path = shelf_added[0]["path"].as_str().unwrap().to_string();
        let shelf_pinned = invoke("toggle_file_shelf_pin", json!({ "path": norm_path })).unwrap();
        assert_eq!(shelf_pinned[0]["pinned"], true);
        let shelf_after = invoke("remove_file_shelf_item", json!({ "path": norm_path })).unwrap();
        assert!(shelf_after.as_array().unwrap().is_empty());

        // Color Swatches
        let swatches = invoke(
            "add_hex_color_swatch",
            json!({ "hex": "#FF6B00", "label": "品牌橙" }),
        )
        .unwrap();
        assert_eq!(swatches.as_array().unwrap().len(), 1);
        assert_eq!(swatches[0]["hex"], "#FF6B00");
        assert_eq!(swatches[0]["cmyk_css"], "C0 M58 Y100 K0");
        let cid = swatches[0]["id"].as_str().unwrap().to_string();
        let after_clr = invoke("delete_color_swatch", json!({ "id": cid })).unwrap();
        assert!(after_clr.as_array().unwrap().is_empty());
    }

    #[test]
    fn invoke_updater_config_skip_and_aip_sync_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![
                get_updater_state,
                save_updater_config_cmd,
                skip_update_version,
                check_aip_sync_status
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };

        let initial = invoke("get_updater_state", json!({})).unwrap();
        assert_eq!(initial["current_version"], "2.0.0");
        assert_eq!(initial["config"]["source_mode"], "github_then_server");
        assert_eq!(initial["resolved_sources"][0]["id"], "github");
        assert_eq!(initial["resolved_sources"][1]["id"], "server");
        assert_eq!(
            initial["resolved_sources"][1]["url"],
            "https://toolbox.nichuan.shop/updates/latest.json"
        );

        let updated = invoke(
            "save_updater_config_cmd",
            json!({
                "update": {
                    "auto_check_on_startup": false,
                    "channel": "beta",
                    "source_mode": "github_then_server",
                    "github_repo": "Muamu925/creative-toolbox",
                    "server_base_url": "https://toolbox.nichuan.shop/updates",
                    "custom_manifest_url": "https://mirror.example.com/latest-beta.json",
                    "clear_skipped_version": false
                }
            }),
        )
        .unwrap();
        assert_eq!(updated["config"]["channel"], "beta");
        assert_eq!(updated["resolved_sources"].as_array().unwrap().len(), 3);
        assert_eq!(
            updated["resolved_sources"][0]["url"],
            "https://github.com/Muamu925/creative-toolbox/releases/latest/download/latest-beta.json"
        );

        let skipped = invoke("skip_update_version", json!({ "version": "2.1.0-beta.1" })).unwrap();
        assert_eq!(skipped["config"]["skipped_version"], "2.1.0-beta.1");

        let sync = invoke("check_aip_sync_status", json!({})).unwrap();
        assert!(sync["hosts"].is_array());
    }

    #[test]
    fn invoke_desktop_shortcut_status_and_system_health_schema() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![
                get_desktop_shortcut_status,
                get_system_health
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };

        let shortcut = invoke("get_desktop_shortcut_status", json!({})).unwrap();
        assert!(shortcut["platform"].is_string());
        assert!(shortcut["supported"].is_boolean());
        assert!(shortcut["exists"].is_boolean());

        let health = invoke("get_system_health", json!({})).unwrap();
        assert!(health["gpu_architecture"].is_string());
        assert!(health["gpus"].is_array());
    }

    #[test]
    fn invoke_idle_autosave_rules_and_config_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![
                get_idle_autosave_state,
                upsert_idle_autosave_rule,
                delete_idle_autosave_rule,
                clear_idle_autosave_events
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &window,
                InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: mock_ipc_url(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|r| r.deserialize::<Value>().unwrap())
        };

        let initial = invoke("get_idle_autosave_state", json!({})).unwrap();
        assert_eq!(initial["config"]["master_enabled"], false);
        assert_eq!(initial["config"]["global_mode"], "observe");
        assert!(initial["config"]["rules"].as_array().unwrap().len() >= 5);

        let added = invoke(
            "upsert_idle_autosave_rule",
            json!({
                "rule": {
                    "id": "figma-desktop",
                    "app_name": "Figma",
                    "match_patterns": ["figma"],
                    "enabled": true,
                    "mode": "notify",
                    "min_interval_secs": 120,
                    "idle_threshold_secs": 4,
                    "skip_untitled_windows": true,
                    "skip_when_aip_active": false
                }
            }),
        )
        .unwrap();
        assert!(added["config"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "figma-desktop"));

        let after_del = invoke(
            "delete_idle_autosave_rule",
            json!({ "ruleId": "figma-desktop" }),
        )
        .unwrap();
        assert!(!after_del["config"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "figma-desktop"));

        let cleared = invoke("clear_idle_autosave_events", json!({})).unwrap();
        assert!(cleared["events"].as_array().unwrap().is_empty());
    }

    #[test]
    fn invoke_install_marketplace_plugin_from_bundled_template() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let ctx = AppContext::initialize(tmp.path().into(), root.into()).unwrap();
        let app = mock_builder()
            .manage(Arc::new(ctx))
            .invoke_handler(tauri::generate_handler![install_marketplace_plugin])
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let res = get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "install_marketplace_plugin".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: mock_ipc_url(),
                body: tauri::ipc::InvokeBody::Json(json!({ "pluginId": "oxipng-optimize" })),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.into(),
            },
        )
        .unwrap()
        .deserialize::<Value>()
        .unwrap();
        assert_eq!(res[0]["id"], "oxipng-optimize");
        assert!(res[1]["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["manifest"]["id"] == "oxipng-optimize"));
    }
}
