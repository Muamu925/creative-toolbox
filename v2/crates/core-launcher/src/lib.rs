pub mod discovery;
pub mod profile;
pub mod runner;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum LauncherError {
    #[error("启动档案配置无效：{0}")]
    InvalidInput(String),
    #[error("未找到目标或目录：{0}")]
    NotFound(String),
    #[error("当前操作系统不支持该启动类型：{0}")]
    UnsupportedPlatform(String),
    #[error("启动前 Hook 需要授权确认：{reason}")]
    HookApprovalRequired { fingerprint: String, reason: String },
    #[error("启动前 Hook 执行失败：{0}")]
    HookFailed(String),
    #[error("启动目标程序失败：{0}")]
    LaunchFailed(String),
    #[error("网络请求失败：{0}")]
    Network(String),
    #[error("读写启动档案状态失败：{0}")]
    State(#[from] core_plugin::StateError),
    #[error("文件操作失败：{0}")]
    Io(#[from] std::io::Error),
}

pub use discovery::{detect_linked_tools, discover_local_apps, DiscoveredApp, LinkedToolStatus};
pub use profile::{
    to_posix_tz_value, validate_timezone, AppTargetKind, HookApprovalRecord, HookSpec,
    LauncherProfile, LauncherState, LinkedAccountTool, LAUNCHER_STATE_FILE, SCHEMA_VERSION_V1,
};
pub use runner::{
    launch, preflight, probe_public_ip_timezone, HookPreflight, LaunchPlan, LaunchReceipt,
    PublicIpTimezoneHint,
};
