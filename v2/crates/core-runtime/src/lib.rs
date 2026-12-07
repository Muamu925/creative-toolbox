pub mod catalog;
pub mod detector;
pub mod downloader;
mod process;
pub mod runner;

use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("{0}")]
    State(#[from] core_plugin::StateError),
    #[error("插件已禁用")]
    Disabled,
    #[error("当前操作需要插件声明 {0}")]
    PermissionDenied(&'static str),
    #[error("参数无效：{0}")]
    InvalidInput(String),
    #[error("文件读写失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("JSON 解析失败：{0}")]
    Json(#[from] serde_json::Error),
    #[error("网络请求失败：{0}")]
    Http(String),
    #[error("SHA-256 校验不匹配：预期 {expected}，实际 {actual}")]
    Sha256Mismatch { expected: String, actual: String },
    #[error("压缩包包含非法路径（已拦截路径穿越）：{0}")]
    UnsafeArchivePath(String),
    #[error("解压失败：{0}")]
    Archive(String),
    #[error("未找到目标可执行文件或应用：{0}")]
    BinaryNotFound(String),
    #[error("不支持的插件动作类型：{0}")]
    UnsupportedAction(String),
    #[error("未提供输入文件")]
    MissingInputFiles,
    #[error("命令执行失败（退出码 {code:?}）：{stderr}")]
    CommandFailed { code: Option<i32>, stderr: String },
    #[error("内置引擎执行失败：{0}")]
    BuiltinEngineFailed(String),
    #[error("路径不存在：{0}")]
    PathNotFound(PathBuf),
}

pub use catalog::{
    default_runtime_specs, ExternalToolCatalog, ExternalToolDetect, ExternalToolDetectMac,
    ExternalToolDetectWin, ExternalToolEntry, MarketplaceIndex, MarketplaceIndexEntry,
    RuntimePlatformAsset, RuntimeSpec, RuntimesState,
};
pub use detector::{
    detect_external_tool, detect_runtime, launch_external_tool, DetectedLocation, DetectionSource,
};
pub use downloader::{
    compute_sha256, extract_archive_safely, install_runtime_from_url, verify_sha256,
};
pub use runner::{
    resolve_args, run_cli_plugin, run_cli_plugin_controlled, FileExecutionResult, PluginRunReport,
    RunControl,
};
