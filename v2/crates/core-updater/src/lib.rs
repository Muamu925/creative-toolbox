pub mod aip_sync;
pub mod client;
pub mod config;
pub mod installer;
pub mod manifest;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum UpdaterError {
    #[error("状态存储错误：{0}")]
    State(#[from] core_plugin::StateError),
    #[error("更新配置或地址无效：{0}")]
    InvalidConfig(String),
    #[error("更新源请求失败：{0}")]
    Network(String),
    #[error("更新清单解析失败：{0}")]
    InvalidManifest(String),
    #[error("下载已取消")]
    Cancelled,
    #[error("安装包完整性校验失败：{0}")]
    IntegrityMismatch(String),
    #[error("安装包结构不合法或不安全：{0}")]
    UnsafeArchive(String),
    #[error("当前平台暂不支持自动替换：{0}")]
    UnsupportedPlatform(String),
    #[error("文件系统操作失败：{0}")]
    Io(#[from] std::io::Error),
}
