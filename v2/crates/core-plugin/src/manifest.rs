use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use thiserror::Error;

pub const SCHEMA_VERSION_V1: u32 = 1;

#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("不支持的协议版本 {0}，当前仅支持 v{SCHEMA_VERSION_V1}")]
    UnsupportedSchemaVersion(u32),
    #[error("插件 ID 非法（仅允许 2-48 位小写字母、数字和连字符，且首尾须为字母或数字）：{0}")]
    InvalidPluginId(String),
    #[error("必填字段为空：{0}")]
    EmptyField(&'static str),
    #[error("配置字段 key 非法：{0}")]
    InvalidConfigKey(String),
    #[error("配置字段 key 重复：{0}")]
    DuplicateConfigKey(String),
    #[error("下拉选择字段 {0} 必须提供至少一个选项")]
    MissingSelectOptions(String),
    #[error("数值字段 {0} 的最小值不能大于最大值")]
    InvalidNumericRange(String),
    #[error("cli-tool 插件必须声明类型为 cli 的 action，且 binary 与 args_template 不能为空")]
    InvalidCliAction,
    #[error("无效的输出文件后缀：{0}")]
    InvalidSuffix(String),
    #[error("配置字段 {0} 的值不符合清单约束")]
    InvalidConfigValue(String),
    #[error("读取或解析 ct-plugin.json 失败：{0}")]
    Parse(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginKind {
    CliTool,
    AppLauncher,
    HostScript,
    WebPanel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Permission {
    #[serde(rename = "fs.read")]
    FsRead,
    #[serde(rename = "fs.write")]
    FsWrite,
    #[serde(rename = "net.http")]
    NetHttp,
    #[serde(rename = "process.spawn")]
    ProcessSpawn,
    #[serde(rename = "host.illustrator")]
    HostIllustrator,
    #[serde(rename = "host.photoshop")]
    HostPhotoshop,
    #[serde(rename = "clipboard")]
    Clipboard,
    #[serde(rename = "system.fonts")]
    SystemFonts,
    #[serde(rename = "runtime.download")]
    RuntimeDownload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    Builtin,
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeRequirement {
    pub id: String,
    pub kind: RuntimeKind,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigFieldType {
    Text,
    Number,
    Slider,
    Boolean,
    Select,
    Path,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigField {
    pub key: String,
    pub label: String,
    pub field_type: ConfigFieldType,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
    #[serde(default)]
    pub options: Vec<SelectOption>,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMode {
    SingleFile,
    MultiFile,
    None,
}

fn default_input_mode() -> InputMode {
    InputMode::MultiFile
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliAction {
    pub binary: String,
    pub args_template: Vec<String>,
    #[serde(default)]
    pub output_suffix: Option<String>,
    #[serde(default = "default_input_mode")]
    pub input_mode: InputMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherAction {
    #[serde(default)]
    pub target_app: Option<String>,
    #[serde(default)]
    pub supports_timezone: bool,
    #[serde(default)]
    pub supports_proxy: bool,
    #[serde(default)]
    pub supports_hooks: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostScriptAction {
    pub host: String,
    pub script_entry: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PluginActionSpec {
    Cli(CliAction),
    Launcher(LauncherAction),
    HostScript(HostScriptAction),
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub license: String,
    #[serde(default)]
    pub homepage: Option<String>,
    pub kind: PluginKind,
    pub category: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_enabled")]
    pub default_enabled: bool,
    #[serde(default)]
    pub accepted_extensions: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub runtime: Option<RuntimeRequirement>,
    #[serde(default)]
    pub config_schema: Vec<ConfigField>,
    #[serde(default)]
    pub action: Option<PluginActionSpec>,
}

pub fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.len() < 2 || bytes.len() > 48 {
        return false;
    }
    if matches!(id, "aux" | "con" | "nul" | "prn")
        || (id.len() == 4
            && (id.starts_with("com") || id.starts_with("lpt"))
            && matches!(bytes[3], b'1'..=b'9'))
    {
        return false;
    }
    let first = bytes[0];
    let last = bytes[bytes.len() - 1];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    if !(last.is_ascii_lowercase() || last.is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

fn is_valid_config_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl ConfigField {
    fn accepts(&self, value: &Value) -> bool {
        match self.field_type {
            ConfigFieldType::Text | ConfigFieldType::Path => value
                .as_str()
                .is_some_and(|s| !s.contains('\0') && (!self.required || !s.trim().is_empty())),
            ConfigFieldType::Boolean => value.is_boolean(),
            ConfigFieldType::Select => value
                .as_str()
                .is_some_and(|s| self.options.iter().any(|o| o.value == s)),
            ConfigFieldType::Number | ConfigFieldType::Slider => value.as_f64().is_some_and(|n| {
                self.min.is_none_or(|v| n >= v) && self.max.is_none_or(|v| n <= v)
            }),
        }
    }
}

impl PluginManifest {
    pub fn from_json_str(raw: &str) -> Result<Self, ManifestError> {
        let mut manifest: Self =
            serde_json::from_str(raw).map_err(|e| ManifestError::Parse(e.to_string()))?;
        manifest.accepted_extensions = manifest
            .accepted_extensions
            .into_iter()
            .map(|ext| ext.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|ext| !ext.is_empty())
            .collect();
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate_config(
        &self,
        config: &serde_json::Map<String, Value>,
    ) -> Result<(), ManifestError> {
        for field in &self.config_schema {
            let value = config.get(&field.key).or(field.default.as_ref());
            if let Some(value) = value {
                if !field.accepts(value) {
                    return Err(ManifestError::InvalidConfigValue(field.key.clone()));
                }
            } else if field.required {
                return Err(ManifestError::InvalidConfigValue(field.key.clone()));
            }
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.schema_version != SCHEMA_VERSION_V1 {
            return Err(ManifestError::UnsupportedSchemaVersion(self.schema_version));
        }
        if !is_valid_plugin_id(&self.id) {
            return Err(ManifestError::InvalidPluginId(self.id.clone()));
        }
        if self.name.trim().is_empty() {
            return Err(ManifestError::EmptyField("name"));
        }
        if self.version.trim().is_empty() {
            return Err(ManifestError::EmptyField("version"));
        }
        if self.description.trim().is_empty() {
            return Err(ManifestError::EmptyField("description"));
        }
        if self.author.trim().is_empty() {
            return Err(ManifestError::EmptyField("author"));
        }
        if self.license.trim().is_empty() {
            return Err(ManifestError::EmptyField("license"));
        }
        if self.category.trim().is_empty() {
            return Err(ManifestError::EmptyField("category"));
        }

        let mut seen_keys = HashSet::new();
        for field in &self.config_schema {
            if !is_valid_config_key(&field.key) {
                return Err(ManifestError::InvalidConfigKey(field.key.clone()));
            }
            if !seen_keys.insert(field.key.as_str()) {
                return Err(ManifestError::DuplicateConfigKey(field.key.clone()));
            }
            if field.label.trim().is_empty() {
                return Err(ManifestError::EmptyField("config_schema.label"));
            }
            if field.field_type == ConfigFieldType::Select && field.options.is_empty() {
                return Err(ManifestError::MissingSelectOptions(field.key.clone()));
            }
            if field.key == "output_dir"
                && field
                    .default
                    .as_ref()
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.trim().is_empty())
            {
                return Err(ManifestError::InvalidConfigValue(field.key.clone()));
            }
            if field.default.as_ref().is_some_and(|v| !field.accepts(v)) {
                return Err(ManifestError::InvalidConfigValue(field.key.clone()));
            }
            if let (Some(min), Some(max)) = (field.min, field.max) {
                if min > max {
                    return Err(ManifestError::InvalidNumericRange(field.key.clone()));
                }
            }
        }

        if let Some(PluginActionSpec::Cli(cli)) = &self.action {
            if let Some(suffix) = &cli.output_suffix {
                if suffix.is_empty()
                    || suffix.len() > 128
                    || suffix.ends_with(['.', ' '])
                    || suffix.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
                    || suffix.chars().any(char::is_control)
                {
                    return Err(ManifestError::InvalidSuffix(suffix.clone()));
                }
            }
        }
        if self.kind == PluginKind::CliTool {
            match &self.action {
                Some(PluginActionSpec::Cli(cli))
                    if !cli.binary.trim().is_empty() && !cli.args_template.is_empty() => {}
                _ => return Err(ManifestError::InvalidCliAction),
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cli_manifest_json() -> &'static str {
        r#"{
          "schema_version": 1,
          "id": "vtracer-svg",
          "name": "位图转矢量 SVG",
          "version": "1.0.0",
          "description": "将位图转换为矢量图形",
          "author": "Creative Toolbox",
          "license": "MIT",
          "kind": "cli-tool",
          "category": "图像与矢量",
          "accepted_extensions": [".PNG", "jpg"],
          "permissions": ["fs.read", "fs.write"],
          "config_schema": [
            {
              "key": "color_mode",
              "label": "色彩模式",
              "field_type": "select",
              "default": "color",
              "options": [
                { "value": "color", "label": "彩色" },
                { "value": "binary", "label": "黑白" }
              ]
            }
          ],
          "action": {
            "type": "cli",
            "binary": "builtin:vtracer",
            "output_suffix": ".svg",
            "args_template": ["--input", "{{input}}", "--output", "{{output}}"]
          }
        }"#
    }

    #[test]
    fn validates_valid_cli_manifest_and_normalizes_extensions() {
        let manifest = PluginManifest::from_json_str(sample_cli_manifest_json()).unwrap();
        assert_eq!(manifest.id, "vtracer-svg");
        assert_eq!(manifest.accepted_extensions, vec!["png", "jpg"]);
        assert!(manifest.default_enabled);
    }

    #[test]
    fn rejects_path_traversal_plugin_ids() {
        for bad_id in ["../evil", "a", "UPPER", "bad_underscore", "-dash", "dash-"] {
            assert!(
                !is_valid_plugin_id(bad_id),
                "expected {bad_id} to be invalid"
            );
        }
    }

    #[test]
    fn rejects_unsupported_schema_and_duplicate_keys() {
        let bad_schema =
            sample_cli_manifest_json().replace("\"schema_version\": 1", "\"schema_version\": 2");
        assert!(matches!(
            PluginManifest::from_json_str(&bad_schema),
            Err(ManifestError::UnsupportedSchemaVersion(2))
        ));

        let dup_keys = r#"{
          "schema_version": 1,
          "id": "dup-test",
          "name": "测试",
          "version": "1.0.0",
          "description": "desc",
          "author": "a",
          "license": "MIT",
          "kind": "web-panel",
          "category": "工具",
          "config_schema": [
            { "key": "k1", "label": "A", "field_type": "text" },
            { "key": "k1", "label": "B", "field_type": "text" }
          ]
        }"#;
        assert!(matches!(
            PluginManifest::from_json_str(dup_keys),
            Err(ManifestError::DuplicateConfigKey(_))
        ));
    }

    #[test]
    fn rejects_cli_plugin_without_cli_action() {
        let missing_action = r#"{
          "schema_version": 1,
          "id": "missing-action",
          "name": "缺失动作",
          "version": "1.0.0",
          "description": "desc",
          "author": "a",
          "license": "MIT",
          "kind": "cli-tool",
          "category": "工具"
        }"#;
        assert!(matches!(
            PluginManifest::from_json_str(missing_action),
            Err(ManifestError::InvalidCliAction)
        ));
    }
}
