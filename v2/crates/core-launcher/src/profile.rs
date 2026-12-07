use crate::LauncherError;
use core_plugin::storage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const LAUNCHER_STATE_FILE: &str = "launcher-profiles.json";
pub const SCHEMA_VERSION_V1: u32 = 1;

const FORBIDDEN_ENV_KEYS: &[&str] = &[
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "DYLD_FRAMEWORK_PATH",
    "NODE_OPTIONS",
    "PYTHONSTARTUP",
    "BASH_ENV",
    "ENV",
];

const FORBIDDEN_HOOK_SHELLS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "fish",
    "ksh",
    "cmd",
    "cmd.exe",
    "powershell",
    "powershell.exe",
    "pwsh",
    "pwsh.exe",
];

fn default_schema_version() -> u32 {
    SCHEMA_VERSION_V1
}

fn default_hook_timeout() -> u64 {
    15
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTargetKind {
    MacosApp,
    WindowsExe,
    WindowsMsix,
    Cli,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkedAccountTool {
    #[default]
    None,
    CcSwitch,
    CockpitTools,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookSpec {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_hook_timeout")]
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherProfile {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub target: String,
    pub app_kind: AppTargetKind,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub working_dir: Option<String>,
    pub timezone: String,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub proxy_url: Option<String>,
    #[serde(default)]
    pub isolated_data_dir: Option<String>,
    #[serde(default)]
    pub env_overrides: BTreeMap<String, String>,
    #[serde(default)]
    pub linked_tool: LinkedAccountTool,
    #[serde(default)]
    pub linked_profile_ref: Option<String>,
    #[serde(default)]
    pub hook: Option<HookSpec>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookApprovalRecord {
    pub profile_id: String,
    pub executable_path: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub executable_sha256: String,
    pub fingerprint: String,
    pub approved_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub profiles: Vec<LauncherProfile>,
    #[serde(default)]
    pub approvals: BTreeMap<String, HookApprovalRecord>,
}

impl Default for LauncherState {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION_V1,
            profiles: Vec::new(),
            approvals: BTreeMap::new(),
        }
    }
}

impl LauncherState {
    pub fn load_or_recover(data_dir: &Path) -> Result<(Self, Option<PathBuf>), LauncherError> {
        Ok(storage::load_or_recover(
            &data_dir.join(LAUNCHER_STATE_FILE),
        )?)
    }

    pub fn save_atomic(&self, data_dir: &Path) -> Result<(), LauncherError> {
        Ok(storage::save_state(
            &data_dir.join(LAUNCHER_STATE_FILE),
            self,
        )?)
    }

    pub fn get_profile(&self, id: &str) -> Option<&LauncherProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn upsert_profile(&mut self, profile: LauncherProfile) -> Result<(), LauncherError> {
        profile.validate()?;
        if let Some(slot) = self.profiles.iter_mut().find(|p| p.id == profile.id) {
            *slot = profile;
        } else {
            self.profiles.push(profile);
        }
        Ok(())
    }

    pub fn remove_profile(&mut self, id: &str) -> bool {
        let before = self.profiles.len();
        self.profiles.retain(|p| p.id != id);
        self.approvals.remove(id);
        self.profiles.len() < before
    }
}

pub fn is_valid_profile_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.len() < 2 || bytes.len() > 64 {
        return false;
    }
    let first = bytes[0];
    let last = bytes[bytes.len() - 1];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit())
        || !(last.is_ascii_lowercase() || last.is_ascii_digit())
    {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

pub fn is_valid_env_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !(bytes[0].is_ascii_uppercase() || bytes[0] == b'_') {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
}

pub fn is_forbidden_env_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    FORBIDDEN_ENV_KEYS.contains(&upper.as_str())
        || upper.starts_with("LD_")
        || upper.starts_with("DYLD_")
}

fn parse_fixed_utc_offset_minutes(tz: &str) -> Option<i32> {
    if tz == "UTC" {
        return Some(0);
    }
    let rest = tz.strip_prefix("UTC")?;
    let (sign, body) = if let Some(r) = rest.strip_prefix('+') {
        (1, r)
    } else {
        let r = rest.strip_prefix('-')?;
        (-1, r)
    };
    let (hh_str, mm_str) = body.split_once(':')?;
    if hh_str.len() != 2 || mm_str.len() != 2 {
        return None;
    }
    let hh: i32 = hh_str.parse().ok()?;
    let mm: i32 = mm_str.parse().ok()?;
    if !matches!(mm, 0 | 15 | 30 | 45) {
        return None;
    }
    let total = sign * (hh * 60 + mm);
    if (-12 * 60..=14 * 60).contains(&total) {
        Some(total)
    } else {
        None
    }
}

pub fn validate_timezone(tz: &str) -> Result<(), LauncherError> {
    let trimmed = tz.trim();
    if trimmed.is_empty() || trimmed.len() > 64 || trimmed.contains('\0') {
        return Err(LauncherError::InvalidInput(
            "时区标识不能为空或包含非法字符".into(),
        ));
    }
    if parse_fixed_utc_offset_minutes(trimmed).is_some() {
        return Ok(());
    }
    if trimmed.contains("..") || trimmed.starts_with('/') || trimmed.ends_with('/') {
        return Err(LauncherError::InvalidInput(format!(
            "时区标识格式无效：{trimmed}"
        )));
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(LauncherError::InvalidInput(format!(
            "时区标识不能包含空白：{trimmed}"
        )));
    }
    let segments: Vec<&str> = trimmed.split('/').collect();
    if segments.iter().any(|seg| {
        seg.is_empty()
            || !seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+'))
    }) {
        return Err(LauncherError::InvalidInput(format!(
            "时区标识格式无效：{trimmed}"
        )));
    }
    Ok(())
}

pub fn to_posix_tz_value(tz: &str) -> Result<String, LauncherError> {
    let trimmed = tz.trim();
    validate_timezone(trimmed)?;
    if let Some(minutes) = parse_fixed_utc_offset_minutes(trimmed) {
        if minutes == 0 {
            return Ok("UTC0".to_string());
        }
        // POSIX TZ offset sign is inverted relative to UTC offset (UTC+08:00 -> UTC-8)
        let posix_sign = if minutes > 0 { '-' } else { '+' };
        let abs = minutes.abs();
        let hh = abs / 60;
        let mm = abs % 60;
        if mm == 0 {
            return Ok(format!("UTC{posix_sign}{hh}"));
        }
        return Ok(format!("UTC{posix_sign}{hh}:{mm:02}"));
    }
    Ok(trimmed.to_string())
}

fn check_no_nul(value: &str, label: &str) -> Result<(), LauncherError> {
    if value.contains('\0') {
        return Err(LauncherError::InvalidInput(format!(
            "{label} 包含非法空字符"
        )));
    }
    Ok(())
}

fn validate_optional_path(value: &Option<String>, label: &str) -> Result<(), LauncherError> {
    if let Some(raw) = value {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            check_no_nul(trimmed, label)?;
        }
    }
    Ok(())
}

impl LauncherProfile {
    pub fn validate(&self) -> Result<(), LauncherError> {
        if self.schema_version != SCHEMA_VERSION_V1 {
            return Err(LauncherError::InvalidInput(format!(
                "不支持的档案协议版本：{}",
                self.schema_version
            )));
        }
        if !is_valid_profile_id(&self.id) {
            return Err(LauncherError::InvalidInput(format!(
                "档案 ID 非法（2–64 位小写字母、数字与连字符）：{}",
                self.id
            )));
        }
        if self.name.trim().is_empty() {
            return Err(LauncherError::InvalidInput("档案名称不能为空".into()));
        }
        check_no_nul(&self.name, "档案名称")?;

        if self.target.trim().is_empty() {
            return Err(LauncherError::InvalidInput(
                "目标应用路径或包标识不能为空".into(),
            ));
        }
        check_no_nul(&self.target, "目标路径")?;

        for arg in &self.args {
            check_no_nul(arg, "启动参数")?;
        }
        validate_optional_path(&self.working_dir, "工作目录")?;
        validate_optional_path(&self.isolated_data_dir, "独立数据目录")?;
        validate_timezone(&self.timezone)?;

        if let Some(locale) = &self.locale {
            let trimmed = locale.trim();
            if !trimmed.is_empty() {
                check_no_nul(trimmed, "语言环境")?;
                if trimmed.chars().any(char::is_whitespace) {
                    return Err(LauncherError::InvalidInput("语言环境格式无效".into()));
                }
            }
        }

        if let Some(proxy) = &self.proxy_url {
            let trimmed = proxy.trim();
            if !trimmed.is_empty() {
                check_no_nul(trimmed, "代理地址")?;
                if trimmed.chars().any(char::is_whitespace) {
                    return Err(LauncherError::InvalidInput(
                        "代理地址不能包含空白字符".into(),
                    ));
                }
                let lower = trimmed.to_ascii_lowercase();
                let valid_scheme = ["http://", "https://", "socks5://", "socks5h://"]
                    .iter()
                    .any(|s| lower.starts_with(s));
                if !valid_scheme {
                    return Err(LauncherError::InvalidInput(
                        "代理地址必须以 http://、https://、socks5:// 或 socks5h:// 开头".into(),
                    ));
                }
            }
        }

        for (key, val) in &self.env_overrides {
            if !is_valid_env_key(key) {
                return Err(LauncherError::InvalidInput(format!(
                    "环境变量名非法（仅允许大写字母、数字和下划线）：{key}"
                )));
            }
            if is_forbidden_env_key(key) {
                return Err(LauncherError::InvalidInput(format!(
                    "出于安全策略，禁止注入高危动态库/运行时劫持环境变量：{key}"
                )));
            }
            check_no_nul(val, key)?;
        }

        if let Some(hook) = &self.hook {
            let exe = hook.executable.trim();
            if exe.is_empty() {
                return Err(LauncherError::InvalidInput(
                    "Hook 可执行文件路径不能为空".into(),
                ));
            }
            check_no_nul(exe, "Hook 路径")?;
            let path = Path::new(exe);
            if !path.is_absolute() {
                return Err(LauncherError::InvalidInput(
                    "Hook 可执行文件必须使用绝对路径".into(),
                ));
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_ascii_lowercase();
                if FORBIDDEN_HOOK_SHELLS.contains(&lower.as_str()) {
                    return Err(LauncherError::InvalidInput(format!(
                        "禁止将通用 Shell ({name}) 直接设为 Hook 可执行文件，请使用具体脚本或可执行程序"
                    )));
                }
            }
            if !(1..=120).contains(&hook.timeout_secs) {
                return Err(LauncherError::InvalidInput(
                    "Hook 超时秒数必须在 1–120 之间".into(),
                ));
            }
            for arg in &hook.args {
                check_no_nul(arg, "Hook 参数")?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn sample_profile() -> LauncherProfile {
        LauncherProfile {
            schema_version: SCHEMA_VERSION_V1,
            id: "codex-us".into(),
            name: "Codex 美西档案".into(),
            target: "/usr/bin/env".into(),
            app_kind: AppTargetKind::Cli,
            args: vec![],
            working_dir: None,
            timezone: "America/Los_Angeles".into(),
            locale: Some("en_US.UTF-8".into()),
            proxy_url: Some("socks5://127.0.0.1:1080".into()),
            isolated_data_dir: None,
            env_overrides: BTreeMap::from([("CUSTOM_MODE".into(), "work".into())]),
            linked_tool: LinkedAccountTool::CcSwitch,
            linked_profile_ref: Some("work-us".into()),
            hook: None,
            notes: None,
        }
    }

    #[test]
    fn validates_profile_and_converts_posix_tz() {
        let p = sample_profile();
        p.validate().unwrap();
        assert_eq!(
            to_posix_tz_value("America/Los_Angeles").unwrap(),
            "America/Los_Angeles"
        );
        assert_eq!(to_posix_tz_value("UTC+08:00").unwrap(), "UTC-8");
        assert_eq!(to_posix_tz_value("UTC-05:00").unwrap(), "UTC+5");
        assert_eq!(to_posix_tz_value("UTC+05:30").unwrap(), "UTC-5:30");
        assert_eq!(to_posix_tz_value("UTC").unwrap(), "UTC0");
    }

    #[test]
    fn rejects_dangerous_env_vars_relative_hook_and_shell_wrapper() {
        let mut p = sample_profile();
        p.env_overrides
            .insert("DYLD_INSERT_LIBRARIES".into(), "/tmp/x.dylib".into());
        assert!(matches!(p.validate(), Err(LauncherError::InvalidInput(_))));

        let mut p2 = sample_profile();
        p2.env_overrides
            .insert("LD_PRELOAD".into(), "/tmp/x.so".into());
        assert!(matches!(p2.validate(), Err(LauncherError::InvalidInput(_))));

        let mut p3 = sample_profile();
        p3.hook = Some(HookSpec {
            executable: "relative/hook.sh".into(),
            args: vec![],
            timeout_secs: 10,
        });
        assert!(matches!(p3.validate(), Err(LauncherError::InvalidInput(_))));

        let mut p4 = sample_profile();
        p4.hook = Some(HookSpec {
            executable: "/bin/sh".into(),
            args: vec!["-c".into(), "echo hi".into()],
            timeout_secs: 10,
        });
        assert!(matches!(p4.validate(), Err(LauncherError::InvalidInput(_))));
    }

    #[test]
    fn corrupt_launcher_state_is_backed_up_and_recovered() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(LAUNCHER_STATE_FILE);
        fs::write(&path, b"{bad json\xff").unwrap();

        let (mut state, backup) = LauncherState::load_or_recover(dir.path()).unwrap();
        assert!(backup.is_some());
        assert!(state.profiles.is_empty());

        state.upsert_profile(sample_profile()).unwrap();
        state.save_atomic(dir.path()).unwrap();

        let (reloaded, second_backup) = LauncherState::load_or_recover(dir.path()).unwrap();
        assert!(second_backup.is_none());
        assert_eq!(reloaded.profiles.len(), 1);
        assert_eq!(reloaded.profiles[0].id, "codex-us");
    }

    #[test]
    fn rejects_invalid_ids_timezones_and_hook_timeouts() {
        for bad_id in ["x", "UPPER", "-bad", "bad-", "bad_id", "../escape"] {
            let mut p = sample_profile();
            p.id = bad_id.into();
            assert!(matches!(p.validate(), Err(LauncherError::InvalidInput(_))));
        }

        for bad_tz in [
            "",
            "America/../Los_Angeles",
            "UTC+15:00",
            "UTC+08:13",
            "Asia Tokyo",
        ] {
            let mut p = sample_profile();
            p.timezone = bad_tz.into();
            assert!(
                matches!(p.validate(), Err(LauncherError::InvalidInput(_))),
                "expected invalid timezone: {bad_tz}"
            );
        }

        let mut p = sample_profile();
        p.hook = Some(HookSpec {
            executable: "/usr/bin/true".into(),
            args: vec![],
            timeout_secs: 0,
        });
        assert!(matches!(p.validate(), Err(LauncherError::InvalidInput(_))));

        p.hook.as_mut().unwrap().timeout_secs = 121;
        assert!(matches!(p.validate(), Err(LauncherError::InvalidInput(_))));
    }
}
