pub mod clipboard;
pub mod color;
pub mod maintenance;
pub mod ocr;
pub mod shelf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ToolkitError {
    #[error("状态存储错误：{0}")]
    State(#[from] core_plugin::StateError),
    #[error("输入参数无效：{0}")]
    InvalidInput(String),
    #[error("权限受限或路径不安全：{0}")]
    UnsafeOperation(String),
    #[error("当前平台暂不支持该操作：{0}")]
    UnsupportedPlatform(String),
    #[error("系统命令执行失败：{0}")]
    CommandFailed(String),
    #[error("文件读写失败：{0}")]
    Io(#[from] std::io::Error),
}
