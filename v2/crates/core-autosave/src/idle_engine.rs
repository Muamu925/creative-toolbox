use crate::AutosaveError;
use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const IDLE_AUTOSAVE_CONFIG_FILE: &str = "autosave-idle-config.json";
pub const IDLE_AUTOSAVE_EVENTS_FILE: &str = "autosave-idle-events.json";
pub const MAX_IDLE_EVENTS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IdleGuardMode {
    #[default]
    Observe,
    Notify,
    Autosave,
}

impl IdleGuardMode {
    /// Caps a rule's mode by the global master safety mode.
    pub fn effective_with(self, global: Self) -> Self {
        match (global, self) {
            (Self::Observe, _) | (_, Self::Observe) => Self::Observe,
            (Self::Notify, _) | (_, Self::Notify) => Self::Notify,
            (Self::Autosave, Self::Autosave) => Self::Autosave,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdleRule {
    pub id: String,
    pub app_name: String,
    #[serde(default)]
    pub match_patterns: Vec<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub mode: IdleGuardMode,
    #[serde(default = "default_min_interval_secs")]
    pub min_interval_secs: u32,
    #[serde(default = "default_idle_threshold_secs")]
    pub idle_threshold_secs: u32,
    #[serde(default = "default_true")]
    pub skip_untitled_windows: bool,
    #[serde(default)]
    pub skip_when_aip_active: bool,
}

fn default_min_interval_secs() -> u32 {
    180
}

fn default_idle_threshold_secs() -> u32 {
    3
}

fn default_true() -> bool {
    true
}

fn default_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdleAutosaveConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub master_enabled: bool,
    #[serde(default)]
    pub global_mode: IdleGuardMode,
    #[serde(default = "default_idle_rules")]
    pub rules: Vec<IdleRule>,
}

impl Default for IdleAutosaveConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            master_enabled: false,
            global_mode: IdleGuardMode::Observe,
            rules: default_idle_rules(),
        }
    }
}

pub fn default_idle_rules() -> Vec<IdleRule> {
    vec![
        IdleRule {
            id: "adobe-photoshop".to_string(),
            app_name: "Adobe Photoshop".to_string(),
            match_patterns: vec!["photoshop".to_string(), "com.adobe.photoshop".to_string()],
            enabled: true,
            mode: IdleGuardMode::Autosave,
            min_interval_secs: 180,
            idle_threshold_secs: 3,
            skip_untitled_windows: true,
            skip_when_aip_active: false,
        },
        IdleRule {
            id: "adobe-illustrator".to_string(),
            app_name: "Adobe Illustrator".to_string(),
            match_patterns: vec![
                "illustrator".to_string(),
                "com.adobe.illustrator".to_string(),
            ],
            enabled: true,
            mode: IdleGuardMode::Autosave,
            min_interval_secs: 180,
            idle_threshold_secs: 3,
            skip_untitled_windows: true,
            skip_when_aip_active: true,
        },
        IdleRule {
            id: "adobe-premiere".to_string(),
            app_name: "Adobe Premiere Pro".to_string(),
            match_patterns: vec!["premiere".to_string(), "com.adobe.premierepro".to_string()],
            enabled: false,
            mode: IdleGuardMode::Notify,
            min_interval_secs: 300,
            idle_threshold_secs: 5,
            skip_untitled_windows: true,
            skip_when_aip_active: false,
        },
        IdleRule {
            id: "adobe-after-effects".to_string(),
            app_name: "Adobe After Effects".to_string(),
            match_patterns: vec![
                "afterfx".to_string(),
                "after effects".to_string(),
                "com.adobe.aftereffects".to_string(),
            ],
            enabled: false,
            mode: IdleGuardMode::Notify,
            min_interval_secs: 300,
            idle_threshold_secs: 5,
            skip_untitled_windows: true,
            skip_when_aip_active: false,
        },
        IdleRule {
            id: "adobe-indesign".to_string(),
            app_name: "Adobe InDesign".to_string(),
            match_patterns: vec!["indesign".to_string(), "com.adobe.indesign".to_string()],
            enabled: false,
            mode: IdleGuardMode::Autosave,
            min_interval_secs: 180,
            idle_threshold_secs: 3,
            skip_untitled_windows: true,
            skip_when_aip_active: false,
        },
        IdleRule {
            id: "blender".to_string(),
            app_name: "Blender".to_string(),
            match_patterns: vec![
                "blender".to_string(),
                "org.blenderfoundation.blender".to_string(),
            ],
            enabled: false,
            mode: IdleGuardMode::Autosave,
            min_interval_secs: 240,
            idle_threshold_secs: 4,
            skip_untitled_windows: true,
            skip_when_aip_active: false,
        },
        IdleRule {
            id: "cinema-4d".to_string(),
            app_name: "Cinema 4D".to_string(),
            match_patterns: vec![
                "cinema 4d".to_string(),
                "c4d".to_string(),
                "net.maxon.cinema4d".to_string(),
            ],
            enabled: false,
            mode: IdleGuardMode::Notify,
            min_interval_secs: 300,
            idle_threshold_secs: 5,
            skip_untitled_windows: true,
            skip_when_aip_active: false,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleActivityKind {
    Observed,
    Reminded,
    SaveSent,
    SkippedBusy,
    SkippedModal,
    SkippedUntitled,
    SkippedAip,
    PermissionRequired,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdleActivityEvent {
    pub timestamp: String,
    pub rule_id: String,
    pub app_name: String,
    pub window_title: String,
    pub idle_secs: f64,
    pub kind: IdleActivityKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdleRuntimeSnapshot {
    pub config: IdleAutosaveConfig,
    pub platform: String,
    pub accessibility_trusted: bool,
    pub worker_running: bool,
    pub current_foreground_app: Option<String>,
    pub current_window_title: Option<String>,
    pub current_idle_secs: f64,
    pub matched_rule_id: Option<String>,
    pub next_eligible_in_secs: Option<u64>,
    pub aip_coordinator_active: bool,
    pub total_saves_sent: u64,
    pub total_reminders: u64,
    pub events: Vec<IdleActivityEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedIdleEvents {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub total_saves_sent: u64,
    #[serde(default)]
    pub total_reminders: u64,
    #[serde(default)]
    pub events: Vec<IdleActivityEvent>,
}

impl Default for PersistedIdleEvents {
    fn default() -> Self {
        Self {
            schema_version: 1,
            total_saves_sent: 0,
            total_reminders: 0,
            events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForegroundObservation {
    pub app_name: String,
    pub process_name: String,
    pub bundle_id: Option<String>,
    pub window_title: String,
    pub document_path: Option<String>,
    pub idle_secs: f64,
    pub input_pressed: bool,
    pub accessibility_trusted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TickDecision {
    NoMatch,
    WaitingForIdle {
        rule_id: String,
        remaining_idle_secs: u64,
    },
    WaitingForInterval {
        rule_id: String,
        remaining_interval_secs: u64,
    },
    AlreadyHandledIdleEpisode {
        rule_id: String,
    },
    Skipped {
        rule_id: String,
        kind: IdleActivityKind,
        reason: String,
    },
    Execute {
        rule_id: String,
        app_name: String,
        effective_mode: IdleGuardMode,
    },
}

#[derive(Debug, Default, Clone)]
struct RuleRuntimeState {
    last_triggered_at_secs: Option<f64>,
    last_dispatched_save_at_secs: Option<f64>,
    handled_current_idle: bool,
}

impl RuleRuntimeState {
    fn rearm_for_input(&mut self, last_input_secs: f64) {
        // The OS can update its input clock when our shortcut is delivered. A timestamp
        // near that dispatch is not enough evidence of a new user editing episode.
        if self
            .last_dispatched_save_at_secs
            .is_some_and(|dispatch| (dispatch - last_input_secs).abs() <= 1.5)
        {
            return;
        }
        self.handled_current_idle = false;
        self.last_dispatched_save_at_secs = None;
    }
}

#[derive(Debug, Default)]
pub struct IdleGuardEngine {
    per_rule: HashMap<String, RuleRuntimeState>,
    pub events: Vec<IdleActivityEvent>,
    pub total_saves_sent: u64,
    pub total_reminders: u64,
    pub last_foreground_app: Option<String>,
    pub last_window_title: Option<String>,
    pub last_idle_secs: f64,
    pub last_matched_rule_id: Option<String>,
    pub last_next_eligible_in_secs: Option<u64>,
}

pub fn normalize_rule(mut rule: IdleRule) -> Result<IdleRule, AutosaveError> {
    let app_name = rule.app_name.trim().to_string();
    if app_name.is_empty() {
        return Err(AutosaveError::InvalidPath("应用名称不能为空".to_string()));
    }
    let id = rule
        .id
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    if id.is_empty() {
        return Err(AutosaveError::InvalidPath("规则 ID 无效".to_string()));
    }
    let mut patterns: Vec<String> = rule
        .match_patterns
        .into_iter()
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    if patterns.is_empty() {
        patterns.push(app_name.to_ascii_lowercase());
    }
    patterns.sort();
    patterns.dedup();

    rule.id = id;
    rule.app_name = app_name;
    rule.match_patterns = patterns;
    rule.min_interval_secs = rule.min_interval_secs.clamp(30, 3600);
    rule.idle_threshold_secs = rule.idle_threshold_secs.clamp(2, 60);
    Ok(rule)
}

pub fn load_idle_config(
    data_dir: &Path,
) -> Result<(IdleAutosaveConfig, Option<PathBuf>), AutosaveError> {
    let path = data_dir.join(IDLE_AUTOSAVE_CONFIG_FILE);
    if !path.exists() {
        return Ok((IdleAutosaveConfig::default(), None));
    }
    let (mut cfg, backup) = load_or_recover::<IdleAutosaveConfig>(&path)?;
    if cfg.rules.is_empty() {
        cfg.rules = default_idle_rules();
    }
    Ok((cfg, backup))
}

pub fn save_idle_config(data_dir: &Path, config: &IdleAutosaveConfig) -> Result<(), AutosaveError> {
    let path = data_dir.join(IDLE_AUTOSAVE_CONFIG_FILE);
    save_state(&path, config)?;
    Ok(())
}

pub fn load_idle_events(
    data_dir: &Path,
) -> Result<(PersistedIdleEvents, Option<PathBuf>), AutosaveError> {
    let path = data_dir.join(IDLE_AUTOSAVE_EVENTS_FILE);
    if !path.exists() {
        return Ok((PersistedIdleEvents::default(), None));
    }
    let (mut log, backup) = load_or_recover::<PersistedIdleEvents>(&path)?;
    if log.events.len() > MAX_IDLE_EVENTS {
        log.events.truncate(MAX_IDLE_EVENTS);
    }
    Ok((log, backup))
}

pub fn save_idle_events(data_dir: &Path, log: &PersistedIdleEvents) -> Result<(), AutosaveError> {
    let path = data_dir.join(IDLE_AUTOSAVE_EVENTS_FILE);
    save_state(&path, log)?;
    Ok(())
}

/// Decodes a macOS `AXDocument` `file://` URI into an absolute POSIX file path.
pub fn decode_file_uri(uri: &str) -> Option<String> {
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = if let Some(rest) = trimmed.strip_prefix("file://localhost") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        rest
    } else if trimmed.starts_with('/') {
        trimmed
    } else {
        return None;
    };
    let bytes = stripped.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let decoded = String::from_utf8(out).ok()?;
    let decoded = decoded.trim().to_string();
    if decoded.starts_with('/') && decoded.len() > 1 {
        Some(decoded)
    } else {
        None
    }
}

/// Best-effort extraction of an existing Windows file path from a window title
/// (e.g. `C:\Projects\Poster_v2.psd - Adobe Photoshop`).
pub fn extract_windows_path_from_title(title: &str) -> Option<String> {
    let bytes = title.as_bytes();
    for i in 0..bytes.len().saturating_sub(3) {
        if bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/')
        {
            let slice = &title[i..];
            let candidate = slice
                .split(" - ")
                .next()
                .unwrap_or(slice)
                .trim_end_matches([' ', '*', ']', ')'])
                .trim();
            if candidate.len() > 4 && Path::new(candidate).is_file() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

pub fn is_modal_or_unsafe_window_title(title: &str) -> bool {
    let lower = title.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    const UNSAFE_TOKENS: &[&str] = &[
        "save as",
        "另存为",
        "export",
        "导出",
        "open file",
        "打开文件",
        "preferences",
        "首选项",
        "color picker",
        "拾色器",
        "print",
        "打印",
        "new document",
        "新建文档",
        "render settings",
        "渲染设置",
        "batch",
        "批处理",
    ];
    UNSAFE_TOKENS.iter().any(|tok| lower.contains(tok))
}

pub fn is_untitled_window_title(title: &str) -> bool {
    let lower = title.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    const UNTITLED_TOKENS: &[&str] = &["untitled", "未标题", "未命名", "无标题"];
    UNTITLED_TOKENS.iter().any(|tok| lower.contains(tok))
}

pub fn rule_matches_observation(rule: &IdleRule, obs: &ForegroundObservation) -> bool {
    if !rule.enabled || rule.match_patterns.is_empty() {
        return false;
    }
    let haystacks = [
        obs.process_name.to_ascii_lowercase(),
        obs.app_name.to_ascii_lowercase(),
        obs.bundle_id
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase(),
    ];
    rule.match_patterns.iter().any(|pat| {
        let p = pat.trim().to_ascii_lowercase();
        !p.is_empty() && haystacks.iter().any(|h| !h.is_empty() && h.contains(&p))
    })
}

impl IdleGuardEngine {
    pub fn record_save_sent(&mut self, rule_id: &str, now_secs: f64) {
        if let Some(state) = self.per_rule.get_mut(rule_id) {
            state.last_dispatched_save_at_secs = Some(now_secs);
        }
        self.total_saves_sent = self.total_saves_sent.saturating_add(1);
    }

    pub fn hydrate_from_log(&mut self, mut log: PersistedIdleEvents) {
        if log.events.len() > MAX_IDLE_EVENTS {
            log.events.truncate(MAX_IDLE_EVENTS);
        }
        self.events = log.events;
        self.total_saves_sent = log.total_saves_sent;
        self.total_reminders = log.total_reminders;
    }

    pub fn to_persisted_log(&self) -> PersistedIdleEvents {
        PersistedIdleEvents {
            schema_version: 1,
            total_saves_sent: self.total_saves_sent,
            total_reminders: self.total_reminders,
            events: self.events.clone(),
        }
    }

    pub fn push_event(&mut self, event: IdleActivityEvent) {
        self.events.insert(0, event);
        if self.events.len() > MAX_IDLE_EVENTS {
            self.events.truncate(MAX_IDLE_EVENTS);
        }
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Evaluates one deterministic heartbeat against the foreground observation.
    /// Does NOT perform OS input dispatch; returns `TickDecision::Execute` when ready.
    pub fn evaluate_tick(
        &mut self,
        config: &IdleAutosaveConfig,
        obs: &ForegroundObservation,
        now_secs: f64,
        aip_coordinator_active: bool,
    ) -> TickDecision {
        self.last_foreground_app = (!obs.app_name.is_empty()).then(|| obs.app_name.clone());
        self.last_window_title = (!obs.window_title.is_empty()).then(|| obs.window_title.clone());
        self.last_idle_secs = (obs.idle_secs * 10.0).round() / 10.0;
        self.last_matched_rule_id = None;
        self.last_next_eligible_in_secs = None;

        let last_input_secs = now_secs - obs.idle_secs;
        if obs.input_pressed || obs.idle_secs < 1.5 {
            for state in self.per_rule.values_mut() {
                state.rearm_for_input(last_input_secs);
            }
        }

        if !config.master_enabled {
            return TickDecision::NoMatch;
        }

        let Some(rule) = config
            .rules
            .iter()
            .find(|r| rule_matches_observation(r, obs))
        else {
            return TickDecision::NoMatch;
        };

        self.last_matched_rule_id = Some(rule.id.clone());

        let state = self.per_rule.entry(rule.id.clone()).or_default();
        if obs.idle_secs < rule.idle_threshold_secs as f64 {
            state.rearm_for_input(last_input_secs);
            let rem = (rule.idle_threshold_secs as f64 - obs.idle_secs)
                .ceil()
                .max(1.0) as u64;
            self.last_next_eligible_in_secs = Some(rem);
            return TickDecision::WaitingForIdle {
                rule_id: rule.id.clone(),
                remaining_idle_secs: rem,
            };
        }

        if obs.input_pressed {
            state.rearm_for_input(last_input_secs);
            return TickDecision::Skipped {
                rule_id: rule.id.clone(),
                kind: IdleActivityKind::SkippedBusy,
                reason: "检测到鼠标按键或修饰键仍在按住，已静默避让".to_string(),
            };
        }

        if state.handled_current_idle {
            return TickDecision::AlreadyHandledIdleEpisode {
                rule_id: rule.id.clone(),
            };
        }

        if let Some(last) = state.last_triggered_at_secs {
            let elapsed = (now_secs - last).max(0.0);
            let min_interval = rule.min_interval_secs as f64;
            if elapsed < min_interval {
                let rem = (min_interval - elapsed).ceil().max(1.0) as u64;
                self.last_next_eligible_in_secs = Some(rem);
                return TickDecision::WaitingForInterval {
                    rule_id: rule.id.clone(),
                    remaining_interval_secs: rem,
                };
            }
        }

        if rule.skip_when_aip_active && aip_coordinator_active {
            state.handled_current_idle = true;
            state.last_triggered_at_secs = Some(now_secs);
            return TickDecision::Skipped {
                rule_id: rule.id.clone(),
                kind: IdleActivityKind::SkippedAip,
                reason: "检测到 Illustrator 原生 .aip 守护心跳活跃，已自动避让避免重复保存"
                    .to_string(),
            };
        }

        if is_modal_or_unsafe_window_title(&obs.window_title) {
            state.handled_current_idle = true;
            return TickDecision::Skipped {
                rule_id: rule.id.clone(),
                kind: IdleActivityKind::SkippedModal,
                reason: format!(
                    "前台窗口处于对话框状态（{}），已跳过发送保存",
                    obs.window_title
                ),
            };
        }

        if rule.skip_untitled_windows && is_untitled_window_title(&obs.window_title) {
            state.handled_current_idle = true;
            return TickDecision::Skipped {
                rule_id: rule.id.clone(),
                kind: IdleActivityKind::SkippedUntitled,
                reason: format!(
                    "前台文档尚未首次命名保存（{}），已避让以免弹出另存为窗口",
                    obs.window_title
                ),
            };
        }

        let effective_mode = rule.mode.effective_with(config.global_mode);
        if effective_mode == IdleGuardMode::Autosave && !obs.accessibility_trusted {
            state.handled_current_idle = true;
            state.last_triggered_at_secs = Some(now_secs);
            return TickDecision::Skipped {
                rule_id: rule.id.clone(),
                kind: IdleActivityKind::PermissionRequired,
                reason: "尚未获得系统辅助功能权限，请授权后再开启自动发送保存快捷键".to_string(),
            };
        }

        state.handled_current_idle = true;
        state.last_triggered_at_secs = Some(now_secs);
        TickDecision::Execute {
            rule_id: rule.id.clone(),
            app_name: rule.app_name.clone(),
            effective_mode,
        }
    }

    pub fn snapshot(
        &self,
        config: &IdleAutosaveConfig,
        worker_running: bool,
        aip_coordinator_active: bool,
    ) -> IdleRuntimeSnapshot {
        IdleRuntimeSnapshot {
            config: config.clone(),
            platform: current_idle_platform().to_string(),
            accessibility_trusted: check_accessibility_trusted(),
            worker_running,
            current_foreground_app: self.last_foreground_app.clone(),
            current_window_title: self.last_window_title.clone(),
            current_idle_secs: self.last_idle_secs,
            matched_rule_id: self.last_matched_rule_id.clone(),
            next_eligible_in_secs: self.last_next_eligible_in_secs,
            aip_coordinator_active,
            total_saves_sent: self.total_saves_sent,
            total_reminders: self.total_reminders,
            events: self.events.clone(),
        }
    }
}

pub fn current_idle_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        std::env::consts::OS
    }
}

pub fn check_accessibility_trusted() -> bool {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn AXIsProcessTrusted() -> bool;
        }
        unsafe { AXIsProcessTrusted() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

// ── Native OS Foreground + Idle Sensing & Safe Save Dispatch ─────────────────

#[cfg(target_os = "macos")]
fn macos_idle_and_input_state() -> (f64, bool) {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
        fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
        fn CGEventSourceFlagsState(state_id: i32) -> u64;
    }
    const COMBINED_SESSION: i32 = 1;
    const ANY_INPUT_EVENT: u32 = u32::MAX;
    const MODIFIER_MASK: u64 = 0x001E_0000; // Shift | Control | Option | Command

    unsafe {
        let idle = CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION, ANY_INPUT_EVENT);
        let button_down = CGEventSourceButtonState(COMBINED_SESSION, 0)
            || CGEventSourceButtonState(COMBINED_SESSION, 1)
            || CGEventSourceButtonState(COMBINED_SESSION, 2);
        let mods_down = (CGEventSourceFlagsState(COMBINED_SESSION) & MODIFIER_MASK) != 0;
        (
            if idle.is_finite() && idle >= 0.0 {
                idle
            } else {
                0.0
            },
            button_down || mods_down,
        )
    }
}

#[cfg(target_os = "macos")]
pub fn probe_foreground_observation() -> Option<ForegroundObservation> {
    use std::process::Command;

    const JXA_FRONT_APP: &str = r#"
var se = Application("System Events");
var procs = se.applicationProcesses.whose({ frontmost: true });
if (procs.length === 0) { ""; }
else {
  var p = procs[0];
  var name = "";
  var bundle = "";
  var title = "";
  var docUri = "";
  try { name = p.name(); } catch (e) {}
  try { bundle = p.bundleIdentifier() || ""; } catch (e) {}
  try {
    if (p.windows.length > 0) {
      title = p.windows[0].name() || "";
      try { docUri = p.windows[0].attributes.byName("AXDocument").value() || ""; } catch (e2) {}
    }
  } catch (e) {}
  JSON.stringify({ app_name: name, bundle_id: bundle, window_title: title, document_uri: docUri });
}
"#;
    let (idle_secs, input_pressed) = macos_idle_and_input_state();
    let accessibility_trusted = check_accessibility_trusted();
    let output = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", JXA_FRONT_APP])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if raw.is_empty() {
        return None;
    }
    #[derive(Deserialize)]
    struct RawFront {
        #[serde(default)]
        app_name: String,
        #[serde(default)]
        bundle_id: String,
        #[serde(default)]
        window_title: String,
        #[serde(default)]
        document_uri: String,
    }
    let parsed: RawFront = serde_json::from_str(&raw).ok()?;
    let document_path = decode_file_uri(&parsed.document_uri);
    Some(ForegroundObservation {
        process_name: parsed.app_name.clone(),
        app_name: parsed.app_name,
        bundle_id: (!parsed.bundle_id.is_empty()).then_some(parsed.bundle_id),
        window_title: parsed.window_title,
        document_path,
        idle_secs,
        input_pressed,
        accessibility_trusted,
    })
}

#[cfg(target_os = "macos")]
pub fn dispatch_save_shortcut(
    expected_rule: &IdleRule,
    expected: &ForegroundObservation,
) -> Result<(), String> {
    use std::process::Command;

    // Final safety verification immediately before dispatching Cmd+S
    let Some(fresh) = probe_foreground_observation() else {
        return Err("发送前未能复核前台窗口".to_string());
    };
    if !rule_matches_observation(expected_rule, &fresh)
        || fresh.process_name != expected.process_name
        || fresh.window_title != expected.window_title
    {
        return Err("发送前前台应用已切换，已取消保存快捷键".to_string());
    }
    if fresh.input_pressed || fresh.idle_secs < expected_rule.idle_threshold_secs as f64 {
        return Err("发送前检测到新输入，已自动避让".to_string());
    }

    let output = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            r#"tell application "System Events" to keystroke "s" using command down"#,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "发送 ⌘S 快捷键失败（请确认辅助功能权限）".to_string()
        } else {
            stderr
        });
    }
    Ok(())
}

#[cfg(target_os = "windows")]
mod win32 {
    use super::{rule_matches_observation, ForegroundObservation, IdleRule};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::Path;

    #[repr(C)]
    struct LastInputInfo {
        cb_size: u32,
        dw_time: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInputPad {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[allow(dead_code)]
    #[repr(C)]
    union InputUnion {
        ki: KeybdInput,
        _mi: MouseInputPad,
    }

    #[repr(C)]
    struct WinInput {
        input_type: u32,
        u: InputUnion,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
        fn GetForegroundWindow() -> *mut core::ffi::c_void;
        fn GetWindowThreadProcessId(hwnd: *mut core::ffi::c_void, lpdw_process_id: *mut u32)
            -> u32;
        fn GetWindowTextW(
            hwnd: *mut core::ffi::c_void,
            lp_string: *mut u16,
            n_max_count: i32,
        ) -> i32;
        fn GetAsyncKeyState(v_key: i32) -> i16;
        fn SendInput(c_inputs: u32, p_inputs: *const WinInput, cb_size: i32) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
        fn OpenProcess(
            dw_desired_access: u32,
            b_inherit_handle: i32,
            dw_process_id: u32,
        ) -> *mut core::ffi::c_void;
        fn QueryFullProcessImageNameW(
            h_process: *mut core::ffi::c_void,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> i32;
        fn CloseHandle(h_object: *mut core::ffi::c_void) -> i32;
    }

    fn last_user_input_tick() -> Option<u32> {
        let mut info = LastInputInfo {
            cb_size: std::mem::size_of::<LastInputInfo>() as u32,
            dw_time: 0,
        };
        let ok = unsafe { GetLastInputInfo(&mut info) };
        if ok == 0 {
            return None;
        }
        Some(info.dw_time)
    }

    fn read_idle_secs() -> f64 {
        let Some(last_input) = last_user_input_tick() else {
            return 0.0;
        };
        let now = unsafe { GetTickCount() };
        let elapsed_ms = now.wrapping_sub(last_input);
        elapsed_ms as f64 / 1000.0
    }

    fn is_any_mouse_or_modifier_down() -> bool {
        const KEYS: &[i32] = &[
            0x01, // VK_LBUTTON
            0x02, // VK_RBUTTON
            0x04, // VK_MBUTTON
            0x10, // VK_SHIFT
            0x11, // VK_CONTROL
            0x12, // VK_MENU (Alt)
            0x5B, // VK_LWIN
            0x5C, // VK_RWIN
        ];
        KEYS.iter().any(|&vk| unsafe { GetAsyncKeyState(vk) < 0 })
    }

    fn process_exe_name(pid: u32) -> Option<String> {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
        unsafe { CloseHandle(handle) };
        if ok == 0 || len == 0 {
            return None;
        }
        let full = OsString::from_wide(&buf[..len as usize]);
        Path::new(&full)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    }

    pub fn probe_foreground_observation() -> Option<ForegroundObservation> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 {
            return None;
        }

        let mut title_buf = vec![0u16; 512];
        let title_len =
            unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
        let window_title = if title_len > 0 {
            String::from_utf16_lossy(&title_buf[..title_len as usize])
                .trim()
                .to_string()
        } else {
            String::new()
        };

        let exe_name = process_exe_name(pid)?;
        let app_name = exe_name
            .strip_suffix(".exe")
            .or_else(|| exe_name.strip_suffix(".EXE"))
            .unwrap_or(&exe_name)
            .to_string();

        let document_path = super::extract_windows_path_from_title(&window_title);
        Some(ForegroundObservation {
            app_name,
            process_name: exe_name,
            bundle_id: None,
            window_title,
            document_path,
            idle_secs: read_idle_secs(),
            input_pressed: is_any_mouse_or_modifier_down(),
            accessibility_trusted: true,
        })
    }

    pub fn dispatch_save_shortcut(
        expected_rule: &IdleRule,
        expected: &ForegroundObservation,
    ) -> Result<(), String> {
        let Some(fresh) = probe_foreground_observation() else {
            return Err("发送前未能复核前台窗口".to_string());
        };
        if !rule_matches_observation(expected_rule, &fresh)
            || fresh.process_name != expected.process_name
            || fresh.window_title != expected.window_title
        {
            return Err("发送前前台窗口已切换，已取消发送 Ctrl+S".to_string());
        }
        if fresh.input_pressed || fresh.idle_secs < expected_rule.idle_threshold_secs as f64 {
            return Err("发送前检测到新输入，已自动避让".to_string());
        }

        const INPUT_KEYBOARD: u32 = 1;
        const KEYEVENTF_KEYUP: u32 = 0x0002;
        const VK_CONTROL: u16 = 0x11;
        const VK_S: u16 = 0x53;
        let Some(last_user_tick) = last_user_input_tick() else {
            return Err("无法确认最近的用户输入，已跳过发送 Ctrl+S".to_string());
        };
        let input_time = unsafe { GetTickCount() };
        if input_time.wrapping_sub(last_user_tick) < expected_rule.idle_threshold_secs * 1000 {
            return Err("发送前检测到新输入，已自动避让".to_string());
        }

        let make_key = |vk: u16, flags: u32| WinInput {
            input_type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput {
                    w_vk: vk,
                    w_scan: 0,
                    dw_flags: flags,
                    time: input_time,
                    dw_extra_info: 0,
                },
            },
        };

        let inputs = [
            make_key(VK_CONTROL, 0),
            make_key(VK_S, 0),
            make_key(VK_S, KEYEVENTF_KEYUP),
            make_key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];

        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<WinInput>() as i32,
            )
        };
        if sent != inputs.len() as u32 {
            return Err(format!(
                "Ctrl+S 仅送达 {sent}/{} 个按键事件。若目标软件以管理员身份运行，请用普通权限重新启动目标软件后重试。",
                inputs.len()
            ));
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub fn probe_foreground_observation() -> Option<ForegroundObservation> {
    win32::probe_foreground_observation()
}

#[cfg(target_os = "windows")]
pub fn dispatch_save_shortcut(
    expected_rule: &IdleRule,
    expected: &ForegroundObservation,
) -> Result<(), String> {
    win32::dispatch_save_shortcut(expected_rule, expected)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn probe_foreground_observation() -> Option<ForegroundObservation> {
    None
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn dispatch_save_shortcut(
    _expected_rule: &IdleRule,
    _expected: &ForegroundObservation,
) -> Result<(), String> {
    Err("当前系统暂不支持发送自动保存快捷键".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ps_obs(
        idle_secs: f64,
        window_title: &str,
        input_pressed: bool,
    ) -> ForegroundObservation {
        ForegroundObservation {
            app_name: "Adobe Photoshop 2026".to_string(),
            process_name: "Photoshop.exe".to_string(),
            bundle_id: Some("com.adobe.Photoshop".to_string()),
            window_title: window_title.to_string(),
            document_path: None,
            idle_secs,
            input_pressed,
            accessibility_trusted: true,
        }
    }

    #[test]
    fn dispatched_save_does_not_start_another_idle_episode() {
        let cfg = IdleAutosaveConfig {
            master_enabled: true,
            global_mode: IdleGuardMode::Autosave,
            ..Default::default()
        };
        let mut engine = IdleGuardEngine::default();
        let receive = |idle| sample_ps_obs(idle, "poster.psd - Adobe Photoshop", false);
        let TickDecision::Execute { rule_id, .. } =
            engine.evaluate_tick(&cfg, &receive(4.0), 10.0, false)
        else {
            panic!("expected the first idle save");
        };
        engine.record_save_sent(&rule_id, 10.1);

        assert!(matches!(
            engine.evaluate_tick(&cfg, &receive(0.8), 11.0, false),
            TickDecision::WaitingForIdle { .. }
        ));
        assert!(matches!(
            engine.evaluate_tick(&cfg, &receive(200.0), 210.2, false),
            TickDecision::AlreadyHandledIdleEpisode { .. }
        ));
        assert!(matches!(
            engine.evaluate_tick(&cfg, &receive(0.1), 221.0, false),
            TickDecision::WaitingForIdle { .. }
        ));
        assert!(matches!(
            engine.evaluate_tick(&cfg, &receive(4.1), 225.0, false),
            TickDecision::Execute { .. }
        ));
    }

    #[test]
    fn respects_idle_threshold_single_fire_per_episode_and_interval_cooldown() {
        let mut cfg = IdleAutosaveConfig {
            master_enabled: true,
            global_mode: IdleGuardMode::Autosave,
            ..Default::default()
        };
        cfg.rules[0].min_interval_secs = 60;
        cfg.rules[0].idle_threshold_secs = 3;

        let mut engine = IdleGuardEngine::default();

        // Still drawing (idle 1.2s < 3s) -> wait
        let d1 = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(1.2, "主视觉_v4.psd @ 100%", false),
            100.0,
            false,
        );
        assert!(matches!(
            d1,
            TickDecision::WaitingForIdle {
                remaining_idle_secs: 2,
                ..
            }
        ));

        // Idle 3.4s with mouse held -> skipped busy
        let d2 = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(3.4, "主视觉_v4.psd @ 100%", true),
            103.0,
            false,
        );
        assert!(matches!(
            d2,
            TickDecision::Skipped {
                kind: IdleActivityKind::SkippedBusy,
                ..
            }
        ));

        // Idle 3.4s cleanly -> executes autosave!
        let d3 = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(3.4, "主视觉_v4.psd @ 100%", false),
            105.0,
            false,
        );
        assert_eq!(
            d3,
            TickDecision::Execute {
                rule_id: "adobe-photoshop".to_string(),
                app_name: "Adobe Photoshop".to_string(),
                effective_mode: IdleGuardMode::Autosave,
            }
        );

        // User walks away (still idle 120s later, no new input) -> MUST NOT refire in same idle episode!
        let d4 = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(120.0, "主视觉_v4.psd @ 100%", false),
            225.0,
            false,
        );
        assert!(matches!(d4, TickDecision::AlreadyHandledIdleEpisode { .. }));

        // User draws again (idle drops to 0.5s), then pauses 3.5s only 20s after last save -> respects interval cooldown!
        let _ = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(0.5, "主视觉_v4.psd @ 100%", false),
            120.0,
            false,
        );
        let d5 = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(3.5, "主视觉_v4.psd @ 100%", false),
            125.0,
            false,
        );
        assert!(matches!(
            d5,
            TickDecision::WaitingForInterval {
                remaining_interval_secs: 40,
                ..
            }
        ));

        // After 60s cooldown elapsed and fresh idle -> executes again!
        let d6 = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(3.5, "主视觉_v4.psd @ 100%", false),
            170.0,
            false,
        );
        assert!(matches!(d6, TickDecision::Execute { .. }));
    }

    #[test]
    fn skips_modal_dialogs_untitled_docs_and_active_aip_bridge() {
        let cfg = IdleAutosaveConfig {
            master_enabled: true,
            global_mode: IdleGuardMode::Autosave,
            ..Default::default()
        };
        let mut engine = IdleGuardEngine::default();

        // Modal dialog -> skipped
        let d_modal = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(5.0, "另存为 - Adobe Photoshop", false),
            10.0,
            false,
        );
        assert!(matches!(
            d_modal,
            TickDecision::Skipped {
                kind: IdleActivityKind::SkippedModal,
                ..
            }
        ));

        // Fresh input then untitled canvas -> skipped so Save As dialog doesn't interrupt
        let _ = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(0.2, "未标题-1 @ 100%", false),
            12.0,
            false,
        );
        let d_untitled = engine.evaluate_tick(
            &cfg,
            &sample_ps_obs(5.0, "未标题-1 @ 100%", false),
            17.0,
            false,
        );
        assert!(matches!(
            d_untitled,
            TickDecision::Skipped {
                kind: IdleActivityKind::SkippedUntitled,
                ..
            }
        ));

        // Illustrator while macOS .aip coordinator is active -> avoids duplicate save
        let ai_obs = ForegroundObservation {
            app_name: "Adobe Illustrator".to_string(),
            process_name: "Adobe Illustrator".to_string(),
            bundle_id: Some("com.adobe.illustrator".to_string()),
            window_title: "Logo_v3.ai".to_string(),
            document_path: None,
            idle_secs: 6.0,
            input_pressed: false,
            accessibility_trusted: true,
        };
        let d_aip = engine.evaluate_tick(&cfg, &ai_obs, 30.0, true);
        assert!(matches!(
            d_aip,
            TickDecision::Skipped {
                kind: IdleActivityKind::SkippedAip,
                ..
            }
        ));
    }

    #[test]
    fn caps_rule_mode_by_global_observe_or_notify_mode_and_persists_config() {
        assert_eq!(
            IdleGuardMode::Autosave.effective_with(IdleGuardMode::Observe),
            IdleGuardMode::Observe
        );
        assert_eq!(
            IdleGuardMode::Autosave.effective_with(IdleGuardMode::Notify),
            IdleGuardMode::Notify
        );
        assert_eq!(
            IdleGuardMode::Notify.effective_with(IdleGuardMode::Autosave),
            IdleGuardMode::Notify
        );

        let tmp = tempfile::tempdir().unwrap();
        let cfg = IdleAutosaveConfig {
            master_enabled: true,
            global_mode: IdleGuardMode::Notify,
            ..Default::default()
        };
        save_idle_config(tmp.path(), &cfg).unwrap();
        let (loaded, backup) = load_idle_config(tmp.path()).unwrap();
        assert!(backup.is_none());
        assert_eq!(loaded, cfg);

        // Persisted idle event log roundtrip + hydrate
        let mut eng = IdleGuardEngine {
            total_saves_sent: 4,
            total_reminders: 2,
            ..Default::default()
        };
        eng.push_event(IdleActivityEvent {
            timestamp: "2026-12-08T00:00:00Z".to_string(),
            rule_id: "adobe-photoshop".to_string(),
            app_name: "Adobe Photoshop".to_string(),
            window_title: "Poster.psd".to_string(),
            idle_secs: 3.5,
            kind: IdleActivityKind::SaveSent,
            message: "已发送保存快捷键".to_string(),
        });
        save_idle_events(tmp.path(), &eng.to_persisted_log()).unwrap();
        let (loaded_log, ev_backup) = load_idle_events(tmp.path()).unwrap();
        assert!(ev_backup.is_none());
        let mut hydrated = IdleGuardEngine::default();
        hydrated.hydrate_from_log(loaded_log);
        assert_eq!(hydrated.total_saves_sent, 4);
        assert_eq!(hydrated.total_reminders, 2);
        assert_eq!(hydrated.events.len(), 1);

        // macOS AXDocument file URI decoding (including CJK UTF-8 percent encoding)
        assert_eq!(
            decode_file_uri("file:///Users/demo/%E6%B5%8B%E8%AF%95%20Poster.psd").as_deref(),
            Some("/Users/demo/测试 Poster.psd")
        );
        assert_eq!(
            decode_file_uri("file://localhost/tmp/Logo.ai").as_deref(),
            Some("/tmp/Logo.ai")
        );
        assert!(decode_file_uri("https://example.com/a.psd").is_none());
        assert!(extract_windows_path_from_title("No path here").is_none());
    }
}
