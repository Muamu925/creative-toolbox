use crate::RuntimeError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const RUNTIMES_STATE_FILE: &str = "runtimes-state.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalToolDetectMac {
    #[serde(default)]
    pub app_names: Vec<String>,
    #[serde(default)]
    pub bundle_ids: Vec<String>,
    #[serde(default)]
    pub cli_names: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalToolDetectWin {
    #[serde(default)]
    pub exe_names: Vec<String>,
    #[serde(default)]
    pub known_paths: Vec<String>,
    #[serde(default)]
    pub cli_names: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalToolDetect {
    #[serde(default)]
    pub macos: ExternalToolDetectMac,
    #[serde(default)]
    pub windows: ExternalToolDetectWin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalToolEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub summary: String,
    pub license: String,
    pub homepage: String,
    pub releases_url: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub detect: ExternalToolDetect,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalToolCatalog {
    pub schema_version: u32,
    #[serde(default)]
    pub tools: Vec<ExternalToolEntry>,
}

impl ExternalToolCatalog {
    pub fn load(path: &Path) -> Result<Self, RuntimeError> {
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketplaceIndexEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub kind: String,
    pub category: String,
    pub status: String,
    #[serde(default)]
    pub repo_url: Option<String>,
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketplaceIndex {
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub plugins: Vec<MarketplaceIndexEntry>,
}

impl MarketplaceIndex {
    pub fn load(path: &Path) -> Result<Self, RuntimeError> {
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimePlatformAsset {
    pub url: String,
    #[serde(default)]
    pub sha256: Option<String>,
    pub archive_type: String,
    pub binary_subpath: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeSpec {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub binary_name: String,
    pub version: String,
    pub license: String,
    pub homepage: String,
    #[serde(default)]
    pub platforms: BTreeMap<String, RuntimePlatformAsset>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimesState {
    #[serde(default)]
    pub custom_tool_paths: BTreeMap<String, String>,
    #[serde(default)]
    pub custom_runtime_paths: BTreeMap<String, String>,
    #[serde(default)]
    pub installed_runtimes: BTreeMap<String, String>,
}

impl RuntimesState {
    pub fn load(data_dir: &Path) -> Result<Self, RuntimeError> {
        Ok(core_plugin::storage::read_state(
            &data_dir.join(RUNTIMES_STATE_FILE),
        )?)
    }

    pub fn save_atomic(&self, data_dir: &Path) -> Result<(), RuntimeError> {
        Ok(core_plugin::storage::save_state(
            &data_dir.join(RUNTIMES_STATE_FILE),
            self,
        )?)
    }

    pub fn set_custom_tool_path(&mut self, tool_id: &str, custom_path: Option<String>) {
        match custom_path
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
        {
            Some(path) => {
                self.custom_tool_paths.insert(tool_id.to_string(), path);
            }
            None => {
                self.custom_tool_paths.remove(tool_id);
            }
        }
    }

    pub fn set_custom_runtime_path(&mut self, runtime_id: &str, custom_path: Option<String>) {
        match custom_path
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
        {
            Some(path) => {
                self.custom_runtime_paths
                    .insert(runtime_id.to_string(), path);
            }
            None => {
                self.custom_runtime_paths.remove(runtime_id);
            }
        }
    }
}

pub fn default_runtime_specs() -> Vec<RuntimeSpec> {
    vec![
        RuntimeSpec {
            id: "builtin:vtracer".to_string(),
            name: "VTracer 矢量追踪引擎（内置）".to_string(),
            description: "纯 Rust 内置彩色/黑白位图转 SVG 引擎，离线即用，无需额外下载。"
                .to_string(),
            kind: "builtin".to_string(),
            binary_name: "builtin:vtracer".to_string(),
            version: "0.6".to_string(),
            license: "MIT".to_string(),
            homepage: "https://github.com/visioncortex/vtracer".to_string(),
            platforms: BTreeMap::new(),
        },
        RuntimeSpec {
            id: "builtin:image-inspect".to_string(),
            name: "图像元信息检查引擎（内置）".to_string(),
            description: "纯 Rust 内置图像尺寸、色彩深度、体积与 SHA-256 校验引擎。".to_string(),
            kind: "builtin".to_string(),
            binary_name: "builtin:image-inspect".to_string(),
            version: "0.25".to_string(),
            license: "MIT".to_string(),
            homepage: "https://github.com/image-rs/image".to_string(),
            platforms: BTreeMap::new(),
        },
        RuntimeSpec {
            id: "ffmpeg".to_string(),
            name: "FFmpeg 音视频处理引擎".to_string(),
            description:
                "用于视频抽帧、高质量 GIF/WebP 转换与音视频转码。支持探测本机 PATH 或手动绑定路径。"
                    .to_string(),
            kind: "external".to_string(),
            binary_name: "ffmpeg".to_string(),
            version: "system / custom".to_string(),
            license: "LGPL / GPL".to_string(),
            homepage: "https://ffmpeg.org/".to_string(),
            platforms: BTreeMap::new(),
        },
        RuntimeSpec {
            id: "gallery-dl".to_string(),
            name: "gallery-dl 素材抓取引擎".to_string(),
            description: "开源命令行素材采集与本地归档工具。".to_string(),
            kind: "external".to_string(),
            binary_name: "gallery-dl".to_string(),
            version: "system / custom".to_string(),
            license: "GPL-2.0".to_string(),
            homepage: "https://github.com/mikf/gallery-dl".to_string(),
            platforms: BTreeMap::new(),
        },
        RuntimeSpec {
            id: "oxipng".to_string(),
            name: "OxiPNG 无损压缩引擎".to_string(),
            description: "多线程 Rust 无损 PNG 体积优化引擎，适合批量交付前压图。".to_string(),
            kind: "external".to_string(),
            binary_name: "oxipng".to_string(),
            version: "system / custom".to_string(),
            license: "MIT".to_string(),
            homepage: "https://github.com/shssoichiro/oxipng".to_string(),
            platforms: BTreeMap::new(),
        },
    ]
}
