use crate::config::UpdateChannel;
use crate::UpdaterError;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdatePackageKind {
    #[default]
    AppTarGz,
    NsisExe,
    Msi,
    Zip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformAsset {
    pub url: String,
    #[serde(default)]
    pub mirrors: Vec<String>,
    pub sha256: String,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub package_kind: Option<UpdatePackageKind>,
}

impl PlatformAsset {
    pub fn inferred_kind(&self) -> UpdatePackageKind {
        if let Some(kind) = self.package_kind {
            return kind;
        }
        let lower = self.url.to_ascii_lowercase();
        if lower.ends_with(".exe") {
            UpdatePackageKind::NsisExe
        } else if lower.ends_with(".msi") {
            UpdatePackageKind::Msi
        } else if lower.ends_with(".zip") {
            UpdatePackageKind::Zip
        } else {
            UpdatePackageKind::AppTarGz
        }
    }

    pub fn candidate_urls(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.url.trim().is_empty() {
            out.push(self.url.trim().to_string());
        }
        for m in &self.mirrors {
            let trimmed = m.trim();
            if !trimmed.is_empty() && !out.iter().any(|x| x == trimmed) {
                out.push(trimmed.to_string());
            }
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AipPluginMeta {
    pub version: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseManifest {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    pub version: String,
    #[serde(default)]
    pub channel: UpdateChannel,
    #[serde(default)]
    pub pub_date: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub aip_plugin: Option<AipPluginMeta>,
    #[serde(default)]
    pub platforms: BTreeMap<String, PlatformAsset>,
}

fn default_schema() -> u32 {
    1
}

/// Validates that an update URL uses HTTPS (allowing localhost/127.0.0.1 HTTP for local dev/tests).
pub fn validate_update_url(raw: &str) -> Result<(), UpdaterError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(UpdaterError::InvalidConfig(
            "更新地址不能为空或包含空白控制字符".to_string(),
        ));
    }
    let url = reqwest::Url::parse(trimmed)
        .map_err(|_| UpdaterError::InvalidConfig("更新地址格式无效".into()))?;
    if url.host().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err(UpdaterError::InvalidConfig(
            "更新地址须包含主机且不能内嵌账户信息".into(),
        ));
    }
    if url.scheme() == "https"
        || (url.scheme() == "http"
            && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")))
    {
        return Ok(());
    }
    Err(UpdaterError::InvalidConfig(
        "为防止中间人篡改，在线更新地址必须使用 https://（仅本机 127.0.0.1/localhost 允许 http:// 联调）"
            .to_string(),
    ))
}

pub fn current_platform_key() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "darwin-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "darwin-x86_64"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x86_64"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "windows-aarch64"
    }
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64")
    )))]
    {
        "unknown"
    }
}

pub fn platform_display_label(key: &str) -> &'static str {
    match key {
        "darwin-aarch64" => "macOS (Apple Silicon)",
        "darwin-x86_64" => "macOS (Intel)",
        "windows-x86_64" => "Windows (x64)",
        "windows-aarch64" => "Windows (ARM64)",
        _ => "当前系统",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl SemVer {
    pub fn parse(raw: &str) -> Result<Self, UpdaterError> {
        let s = raw.trim().trim_start_matches('v').trim_start_matches('V');
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p.split('+').next().unwrap_or(p).to_string())),
            None => (s.split('+').next().unwrap_or(s), None),
        };
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 {
            return Err(UpdaterError::InvalidManifest(format!(
                "无效语义化版本号：{raw}"
            )));
        }
        let major = parts[0]
            .parse::<u64>()
            .map_err(|_| UpdaterError::InvalidManifest(format!("无效主版本号：{raw}")))?;
        let minor = parts[1]
            .parse::<u64>()
            .map_err(|_| UpdaterError::InvalidManifest(format!("无效次版本号：{raw}")))?;
        let patch = parts[2]
            .parse::<u64>()
            .map_err(|_| UpdaterError::InvalidManifest(format!("无效修订号：{raw}")))?;
        Ok(Self {
            major,
            minor,
            patch,
            pre: pre.filter(|p| !p.is_empty()),
        })
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater, // 2.0.0 > 2.0.0-beta.1
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => compare_prerelease(a, b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut ia = a.split('.');
    let mut ib = b.split('.');
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(pa), Some(pb)) => {
                let ord = match (pa.parse::<u64>(), pb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => pa.cmp(pb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

pub fn is_valid_sha256_hex(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn validate_manifest(manifest: &ReleaseManifest) -> Result<(), UpdaterError> {
    if manifest.schema_version != 1 {
        return Err(UpdaterError::InvalidManifest(format!(
            "不支持的清单协议版本：{}",
            manifest.schema_version
        )));
    }
    SemVer::parse(&manifest.version)?;
    for asset in manifest.platforms.values() {
        validate_update_url(&asset.url)?;
        for m in &asset.mirrors {
            if !m.trim().is_empty() {
                validate_update_url(m)?;
            }
        }
        if !is_valid_sha256_hex(&asset.sha256) {
            return Err(UpdaterError::InvalidManifest(
                "平台资产缺少合法 64 位 SHA-256 校验和".to_string(),
            ));
        }
    }
    Ok(())
}

pub fn is_newer_version(current: &str, candidate: &str) -> Result<bool, UpdaterError> {
    let cur = SemVer::parse(current)?;
    let cand = SemVer::parse(candidate)?;
    Ok(cand > cur)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_and_prerelease_correctly() {
        assert!(is_newer_version("2.0.0-alpha.1", "2.0.0").unwrap());
        assert!(is_newer_version("2.0.0", "2.0.1").unwrap());
        assert!(is_newer_version("2.0.0", "2.1.0-beta.1").unwrap());
        assert!(is_newer_version("2.1.0-beta.1", "2.1.0-beta.2").unwrap());
        assert!(is_newer_version("2.1.0-beta.2", "2.1.0").unwrap());
        assert!(!is_newer_version("2.1.0", "2.1.0").unwrap());
        assert!(!is_newer_version("2.1.0", "2.0.9").unwrap());
    }

    #[test]
    fn enforces_https_except_localhost() {
        assert!(validate_update_url("https://toolbox.nichuan.shop/updates/latest.json").is_ok());
        assert!(validate_update_url("http://127.0.0.1:8080/latest.json").is_ok());
        assert!(validate_update_url("http://example.com/latest.json").is_err());
        assert!(validate_update_url("file:///tmp/latest.json").is_err());
    }
}
