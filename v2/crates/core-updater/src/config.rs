use crate::manifest::validate_update_url;
use crate::UpdaterError;
use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const UPDATER_CONFIG_FILE: &str = "updater-config.json";
pub const DEFAULT_GITHUB_REPO: &str = "Muamu925/creative-toolbox";
pub const DEFAULT_SERVER_BASE_URL: &str = "https://toolbox.nichuan.shop/updates";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

impl UpdateChannel {
    pub fn manifest_filename(self) -> &'static str {
        match self {
            Self::Stable => "latest.json",
            Self::Beta => "latest-beta.json",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateSourceMode {
    /// Priority: GitHub Releases -> Baota Server -> Custom URL (if filled)
    #[default]
    GithubThenServer,
    GithubOnly,
    ServerOnly,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterConfig {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default = "default_true")]
    pub auto_check_on_startup: bool,
    #[serde(default)]
    pub channel: UpdateChannel,
    #[serde(default)]
    pub source_mode: UpdateSourceMode,
    #[serde(default = "default_github_repo")]
    pub github_repo: String,
    #[serde(default = "default_server_base_url")]
    pub server_base_url: String,
    #[serde(default)]
    pub custom_manifest_url: String,
    #[serde(default)]
    pub skipped_version: Option<String>,
    #[serde(default)]
    pub last_checked_at: Option<String>,
}

fn default_schema() -> u32 {
    1
}
fn default_true() -> bool {
    true
}
fn default_github_repo() -> String {
    DEFAULT_GITHUB_REPO.to_string()
}
fn default_server_base_url() -> String {
    DEFAULT_SERVER_BASE_URL.to_string()
}

impl Default for UpdaterConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            auto_check_on_startup: true,
            channel: UpdateChannel::Stable,
            source_mode: UpdateSourceMode::GithubThenServer,
            github_repo: default_github_repo(),
            server_base_url: default_server_base_url(),
            custom_manifest_url: String::new(),
            skipped_version: None,
            last_checked_at: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdaterConfigUpdate {
    pub auto_check_on_startup: bool,
    pub channel: UpdateChannel,
    pub source_mode: UpdateSourceMode,
    pub github_repo: String,
    pub server_base_url: String,
    pub custom_manifest_url: String,
    #[serde(default)]
    pub clear_skipped_version: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedSource {
    pub id: String,
    pub label: String,
    pub url: String,
    pub priority: usize,
}

impl UpdaterConfig {
    pub fn resolve_sources(&self) -> Vec<ResolvedSource> {
        let manifest_name = self.channel.manifest_filename();
        let repo = self.github_repo.trim().trim_matches('/');
        let github_url = if repo.is_empty() {
            String::new()
        } else {
            format!("https://github.com/{repo}/releases/latest/download/{manifest_name}")
        };
        let server_base = self.server_base_url.trim().trim_end_matches('/');
        let server_url = if server_base.is_empty() {
            String::new()
        } else {
            format!("{server_base}/{manifest_name}")
        };
        let custom_url = self.custom_manifest_url.trim().to_string();

        let mut list = Vec::new();
        let mut push_if_valid = |id: &str, label: &str, url: String| {
            if !url.is_empty() {
                let priority = list.len() + 1;
                list.push(ResolvedSource {
                    id: id.to_string(),
                    label: label.to_string(),
                    url,
                    priority,
                });
            }
        };

        match self.source_mode {
            UpdateSourceMode::GithubThenServer => {
                push_if_valid("github", "GitHub Releases", github_url);
                push_if_valid("server", "宝塔个人服务器", server_url);
                push_if_valid("custom", "自定义更新源", custom_url);
            }
            UpdateSourceMode::GithubOnly => {
                push_if_valid("github", "GitHub Releases", github_url);
            }
            UpdateSourceMode::ServerOnly => {
                push_if_valid("server", "宝塔个人服务器", server_url);
            }
            UpdateSourceMode::Custom => {
                push_if_valid("custom", "自定义更新源", custom_url);
            }
        }
        list
    }
}

pub fn load_updater_config(
    data_dir: &Path,
) -> Result<(UpdaterConfig, Option<PathBuf>), UpdaterError> {
    let (cfg, backup) = load_or_recover::<UpdaterConfig>(&data_dir.join(UPDATER_CONFIG_FILE))?;
    Ok((cfg, backup))
}

pub fn save_updater_config(data_dir: &Path, cfg: &UpdaterConfig) -> Result<(), UpdaterError> {
    save_state(&data_dir.join(UPDATER_CONFIG_FILE), cfg)?;
    Ok(())
}

pub fn apply_updater_config_update(
    cfg: &mut UpdaterConfig,
    update: UpdaterConfigUpdate,
) -> Result<(), UpdaterError> {
    let repo = update.github_repo.trim().trim_matches('/').to_string();
    if !repo.is_empty() {
        let parts: Vec<&str> = repo.split('/').collect();
        if parts.len() != 2
            || parts.iter().any(|p| {
                p.is_empty()
                    || !p
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            })
        {
            return Err(UpdaterError::InvalidConfig(
                "GitHub 仓库格式须为 owner/repo（例如 Muamu925/creative-toolbox）".to_string(),
            ));
        }
    }

    let server_base = update
        .server_base_url
        .trim()
        .trim_end_matches('/')
        .to_string();
    if !server_base.is_empty() {
        validate_update_url(&server_base)?;
    }

    let custom_url = update.custom_manifest_url.trim().to_string();
    if !custom_url.is_empty() {
        validate_update_url(&custom_url)?;
    }

    if update.source_mode == UpdateSourceMode::Custom && custom_url.is_empty() {
        return Err(UpdaterError::InvalidConfig(
            "选择「自定义地址」模式时必须填写有效的 HTTPS 清单地址".to_string(),
        ));
    }
    if update.source_mode == UpdateSourceMode::ServerOnly && server_base.is_empty() {
        return Err(UpdaterError::InvalidConfig(
            "选择「仅宝塔个人服务器」模式时必须填写服务器基准地址".to_string(),
        ));
    }

    cfg.auto_check_on_startup = update.auto_check_on_startup;
    cfg.channel = update.channel;
    cfg.source_mode = update.source_mode;
    cfg.github_repo = if repo.is_empty() {
        default_github_repo()
    } else {
        repo
    };
    cfg.server_base_url = server_base;
    cfg.custom_manifest_url = custom_url;
    if update.clear_skipped_version {
        cfg.skipped_version = None;
    }
    Ok(())
}
