use crate::config::{ResolvedSource, UpdaterConfig};
use crate::manifest::{
    current_platform_key, is_newer_version, is_valid_sha256_hex, validate_manifest,
    validate_update_url, PlatformAsset, ReleaseManifest,
};
use crate::UpdaterError;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceProbeResult {
    pub id: String,
    pub label: String,
    pub url: String,
    pub priority: usize,
    pub reachable: bool,
    pub latency_ms: u64,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateCheckStatus {
    UpToDate,
    UpdateAvailable,
    Skipped,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckReport {
    pub status: UpdateCheckStatus,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub channel: String,
    pub pub_date: Option<String>,
    pub notes: String,
    pub matched_source_id: Option<String>,
    pub matched_source_label: Option<String>,
    pub platform_key: String,
    pub asset: Option<PlatformAsset>,
    pub probes: Vec<SourceProbeResult>,
    pub checked_at: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDownloadProgress {
    pub phase: String, // "connecting" | "downloading" | "verifying" | "extracting" | "ready"
    pub source_url: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: u8,
    pub speed_bps: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagedUpdatePackage {
    pub version: String,
    pub archive_path: String,
    pub staged_app_path: String,
    pub sha256: String,
    pub source_url: String,
    pub size_bytes: u64,
}

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

fn read_manifest_body(reader: impl Read) -> std::io::Result<String> {
    let mut body = String::new();
    reader
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_string(&mut body)?;
    if body.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(std::io::Error::other("更新清单超过 1 MiB"));
    }
    Ok(body)
}

fn build_client(timeout_secs: u64) -> Result<Client, UpdaterError> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 8
                || validate_update_url(attempt.url().as_str()).is_err()
                || (attempt.url().scheme() != "https"
                    && attempt.previous().iter().any(|url| url.scheme() == "https"))
            {
                return attempt.error("更新源重定向无效");
            }
            attempt.follow()
        }))
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!(
            "CreativeToolboxV2/{} ({})",
            env!("CARGO_PKG_VERSION"),
            current_platform_key()
        ))
        .build()
        .map_err(|e| UpdaterError::Network(format!("初始化 HTTP 客户端失败：{e}")))
}

fn fetch_manifest_from_source(
    client: &Client,
    src: &ResolvedSource,
) -> (Result<ReleaseManifest, String>, SourceProbeResult) {
    let started = Instant::now();
    if let Err(err) = validate_update_url(&src.url) {
        let msg = err.to_string();
        return (
            Err(msg.clone()),
            SourceProbeResult {
                id: src.id.clone(),
                label: src.label.clone(),
                url: src.url.clone(),
                priority: src.priority,
                reachable: false,
                latency_ms: started.elapsed().as_millis() as u64,
                detail: Some(msg),
            },
        );
    }

    let resp = match client.get(&src.url).send() {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("连接失败：{e}");
            return (
                Err(msg.clone()),
                SourceProbeResult {
                    id: src.id.clone(),
                    label: src.label.clone(),
                    url: src.url.clone(),
                    priority: src.priority,
                    reachable: false,
                    latency_ms: started.elapsed().as_millis() as u64,
                    detail: Some(msg),
                },
            );
        }
    };

    let status = resp.status();
    if !status.is_success() {
        let msg = format!("HTTP {}", status.as_u16());
        return (
            Err(msg.clone()),
            SourceProbeResult {
                id: src.id.clone(),
                label: src.label.clone(),
                url: src.url.clone(),
                priority: src.priority,
                reachable: false,
                latency_ms: started.elapsed().as_millis() as u64,
                detail: Some(msg),
            },
        );
    }

    let body = match read_manifest_body(resp) {
        Ok(t) => t,
        Err(e) => {
            let msg = format!("读取清单失败：{e}");
            return (
                Err(msg.clone()),
                SourceProbeResult {
                    id: src.id.clone(),
                    label: src.label.clone(),
                    url: src.url.clone(),
                    priority: src.priority,
                    reachable: false,
                    latency_ms: started.elapsed().as_millis() as u64,
                    detail: Some(msg),
                },
            );
        }
    };

    let parsed: ReleaseManifest = match serde_json::from_str(&body) {
        Ok(m) => m,
        Err(e) => {
            let msg = format!("JSON 清单格式无效：{e}");
            return (
                Err(msg.clone()),
                SourceProbeResult {
                    id: src.id.clone(),
                    label: src.label.clone(),
                    url: src.url.clone(),
                    priority: src.priority,
                    reachable: false,
                    latency_ms: started.elapsed().as_millis() as u64,
                    detail: Some(msg),
                },
            );
        }
    };

    if let Err(e) = validate_manifest(&parsed) {
        let msg = e.to_string();
        return (
            Err(msg.clone()),
            SourceProbeResult {
                id: src.id.clone(),
                label: src.label.clone(),
                url: src.url.clone(),
                priority: src.priority,
                reachable: false,
                latency_ms: started.elapsed().as_millis() as u64,
                detail: Some(msg),
            },
        );
    }

    let latency = started.elapsed().as_millis() as u64;
    let ver = parsed.version.clone();
    (
        Ok(parsed),
        SourceProbeResult {
            id: src.id.clone(),
            label: src.label.clone(),
            url: src.url.clone(),
            priority: src.priority,
            reachable: true,
            latency_ms: latency,
            detail: Some(format!("v{ver}")),
        },
    )
}

/// Checks updates following priority order (e.g., GitHub Releases -> Baota Server -> Custom).
/// Stops at the first valid manifest unless `probe_all` is true.
pub fn check_for_updates(
    cfg: &UpdaterConfig,
    current_version: &str,
    force_ignore_skipped: bool,
    probe_all: bool,
) -> UpdateCheckReport {
    let client = match build_client(8) {
        Ok(c) => c,
        Err(e) => {
            return UpdateCheckReport {
                status: UpdateCheckStatus::Error,
                current_version: current_version.to_string(),
                latest_version: None,
                channel: format!("{:?}", cfg.channel).to_lowercase(),
                pub_date: None,
                notes: String::new(),
                matched_source_id: None,
                matched_source_label: None,
                platform_key: current_platform_key().to_string(),
                asset: None,
                probes: Vec::new(),
                checked_at: chrono::Utc::now().to_rfc3339(),
                error_message: Some(e.to_string()),
            };
        }
    };
    check_for_updates_with(
        cfg,
        current_version,
        force_ignore_skipped,
        probe_all,
        |src| fetch_manifest_from_source(&client, src),
    )
}

pub fn check_for_updates_with<F>(
    cfg: &UpdaterConfig,
    current_version: &str,
    force_ignore_skipped: bool,
    probe_all: bool,
    mut fetcher: F,
) -> UpdateCheckReport
where
    F: FnMut(&ResolvedSource) -> (Result<ReleaseManifest, String>, SourceProbeResult),
{
    let checked_at = chrono::Utc::now().to_rfc3339();
    let platform_key = current_platform_key().to_string();
    let sources = cfg.resolve_sources();
    if sources.is_empty() {
        return UpdateCheckReport {
            status: UpdateCheckStatus::Error,
            current_version: current_version.to_string(),
            latest_version: None,
            channel: format!("{:?}", cfg.channel).to_lowercase(),
            pub_date: None,
            notes: String::new(),
            matched_source_id: None,
            matched_source_label: None,
            platform_key,
            asset: None,
            probes: Vec::new(),
            checked_at,
            error_message: Some("未配置任何有效的更新源地址".to_string()),
        };
    }

    let mut probes = Vec::new();
    let mut matched: Option<(ResolvedSource, ReleaseManifest)> = None;
    let mut errors = Vec::new();

    for src in sources {
        let (res, probe) = fetcher(&src);
        if res.as_ref().is_ok_and(|m| m.channel != cfg.channel) {
            let msg = format!("{}：清单通道与配置不匹配", src.label);
            probes.push(SourceProbeResult {
                detail: Some(msg.clone()),
                ..probe
            });
            errors.push(msg);
            continue;
        }
        probes.push(probe);
        match res {
            Ok(manifest) => {
                if matched.is_none() {
                    matched = Some((src, manifest));
                }
                if !probe_all {
                    break;
                }
            }
            Err(err) => {
                errors.push(format!("{}：{}", src.label, err));
            }
        }
    }

    let Some((src, manifest)) = matched else {
        return UpdateCheckReport {
            status: UpdateCheckStatus::Error,
            current_version: current_version.to_string(),
            latest_version: None,
            channel: format!("{:?}", cfg.channel).to_lowercase(),
            pub_date: None,
            notes: String::new(),
            matched_source_id: None,
            matched_source_label: None,
            platform_key,
            asset: None,
            probes,
            checked_at,
            error_message: Some(format!("全部更新源均不可达：{}", errors.join("；"))),
        };
    };

    let newer = is_newer_version(current_version, &manifest.version).unwrap_or(false);
    let asset = manifest.platforms.get(&platform_key).cloned();
    let is_skipped = !force_ignore_skipped
        && cfg
            .skipped_version
            .as_deref()
            .is_some_and(|s| s.trim() == manifest.version.trim());

    let status = if !newer {
        UpdateCheckStatus::UpToDate
    } else if is_skipped {
        UpdateCheckStatus::Skipped
    } else {
        UpdateCheckStatus::UpdateAvailable
    };

    UpdateCheckReport {
        status,
        current_version: current_version.to_string(),
        latest_version: Some(manifest.version),
        channel: format!("{:?}", manifest.channel).to_lowercase(),
        pub_date: if manifest.pub_date.is_empty() {
            None
        } else {
            Some(manifest.pub_date)
        },
        notes: manifest.notes,
        matched_source_id: Some(src.id),
        matched_source_label: Some(src.label),
        platform_key,
        asset,
        probes,
        checked_at,
        error_message: None,
    }
}

pub struct StreamVerifyTarget<'a> {
    pub total_bytes: Option<u64>,
    pub source_url: &'a str,
    pub source_hint: &'a str,
    pub expected_sha256: &'a str,
    pub dest_dir: &'a Path,
    pub part_name: &'a str,
}

pub fn stream_and_verify_reader<R, F>(
    mut reader: R,
    target: &StreamVerifyTarget<'_>,
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<(PathBuf, u64), UpdaterError>
where
    R: Read,
    F: FnMut(UpdateDownloadProgress),
{
    let total_bytes = target.total_bytes;
    let source_url = target.source_url;
    let source_hint = target.source_hint;
    let expected_sha256 = target.expected_sha256;
    let dest_dir = target.dest_dir;
    if total_bytes.is_some_and(|n| n > MAX_DOWNLOAD_BYTES) {
        return Err(UpdaterError::InvalidManifest("更新包超过 512 MiB".into()));
    }
    if !is_valid_sha256_hex(expected_sha256) {
        return Err(UpdaterError::InvalidManifest(
            "更新包缺少有效 64 位 SHA-256 校验值".to_string(),
        ));
    }
    let expected_lower = expected_sha256.trim().to_ascii_lowercase();
    fs::create_dir_all(dest_dir)?;

    let mut file = tempfile::NamedTempFile::new_in(dest_dir)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut downloaded = 0u64;
    let started = Instant::now();
    let mut last_emit = Instant::now();

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(UpdaterError::Cancelled);
        }
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if downloaded + n as u64 > MAX_DOWNLOAD_BYTES {
                    return Err(UpdaterError::InvalidManifest("更新包超过 512 MiB".into()));
                }
                file.write_all(&buf[..n])?;
                hasher.update(&buf[..n]);
                downloaded = downloaded.saturating_add(n as u64);
                if last_emit.elapsed() >= Duration::from_millis(120) {
                    let elapsed = started.elapsed().as_secs_f64().max(0.05);
                    let speed_bps = (downloaded as f64 / elapsed) as u64;
                    let percent = total_bytes
                        .filter(|t| *t > 0)
                        .map(|t| ((downloaded.saturating_mul(100)) / t).min(99) as u8)
                        .unwrap_or(0);
                    on_progress(UpdateDownloadProgress {
                        phase: "downloading".to_string(),
                        source_url: source_url.to_string(),
                        downloaded_bytes: downloaded,
                        total_bytes,
                        percent,
                        speed_bps,
                        message: format!("正在从{source_hint}下载更新包..."),
                    });
                    last_emit = Instant::now();
                }
            }
            Err(e) => {
                return Err(UpdaterError::Network(format!("下载中断：{e}")));
            }
        }
    }

    on_progress(UpdateDownloadProgress {
        phase: "verifying".to_string(),
        source_url: source_url.to_string(),
        downloaded_bytes: downloaded,
        total_bytes: Some(downloaded),
        percent: 100,
        speed_bps: 0,
        message: "正在执行 SHA-256 完整性校验...".to_string(),
    });

    let actual_hex = hex::encode(hasher.finalize());
    if actual_hex != expected_lower {
        return Err(UpdaterError::IntegrityMismatch(format!(
            "期望 {expected_lower}，实际 {actual_hex}（已删除损坏文件）"
        )));
    }

    let final_path = dest_dir.join("verified-update.app.tar.gz");
    if cancel_flag.load(Ordering::Relaxed) {
        return Err(UpdaterError::Cancelled);
    }
    file.as_file().sync_all()?;
    file.persist(&final_path).map_err(|e| e.error)?;
    Ok((final_path, downloaded))
}

/// Streams the update archive from `candidate_urls` (trying primary then mirrors),
/// verifies exact SHA-256 integrity, and returns the verified archive path.
pub fn download_and_verify_archive<F>(
    candidate_urls: &[String],
    expected_sha256: &str,
    dest_dir: &Path,
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<(PathBuf, String, u64), UpdaterError>
where
    F: FnMut(UpdateDownloadProgress),
{
    if candidate_urls.is_empty() {
        return Err(UpdaterError::InvalidConfig(
            "缺少更新包下载地址".to_string(),
        ));
    }
    if !is_valid_sha256_hex(expected_sha256) {
        return Err(UpdaterError::InvalidManifest(
            "更新包缺少有效 64 位 SHA-256 校验值".to_string(),
        ));
    }

    let client = build_client(300)?;
    let mut attempt_errors = Vec::new();

    for (idx, url) in candidate_urls.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(UpdaterError::Cancelled);
        }
        if let Err(e) = validate_update_url(url) {
            attempt_errors.push(format!("{url} ({e})"));
            continue;
        }

        let source_hint = if idx == 0 {
            "主更新源"
        } else {
            "备用镜像源"
        };
        on_progress(UpdateDownloadProgress {
            phase: "connecting".to_string(),
            source_url: url.clone(),
            downloaded_bytes: 0,
            total_bytes: None,
            percent: 0,
            speed_bps: 0,
            message: format!("正在连接{source_hint}..."),
        });

        let resp = match client.get(url).send() {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                attempt_errors.push(format!("HTTP {}", r.status().as_u16()));
                continue;
            }
            Err(e) => {
                attempt_errors.push(e.to_string());
                continue;
            }
        };

        let total_bytes = resp.content_length();
        let part_name = format!("update-download-{idx}.tar.gz.part");
        let target = StreamVerifyTarget {
            total_bytes,
            source_url: url,
            source_hint,
            expected_sha256,
            dest_dir,
            part_name: &part_name,
        };
        match stream_and_verify_reader(resp, &target, cancel_flag, &mut on_progress) {
            Ok((final_path, downloaded)) => return Ok((final_path, url.clone(), downloaded)),
            Err(UpdaterError::Network(err)) => {
                attempt_errors.push(err);
                continue;
            }
            Err(other) => return Err(other),
        }
    }

    Err(UpdaterError::Network(format!(
        "所有下载地址均失败：{}",
        attempt_errors.join("；")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::UpdateSourceMode;
    use std::io::Cursor;

    #[test]
    fn limits_manifest_reads_and_refuses_oversized_downloads_before_writing() {
        assert!(read_manifest_body(std::io::repeat(b'a')).is_err());
        let dir = tempfile::tempdir().unwrap();
        let hash = hex::encode(Sha256::digest([]));
        let target = StreamVerifyTarget {
            total_bytes: Some(MAX_DOWNLOAD_BYTES + 1),
            source_url: "",
            source_hint: "",
            expected_sha256: &hash,
            dest_dir: dir.path(),
            part_name: "download.part",
        };
        assert!(stream_and_verify_reader(
            std::io::empty(),
            &target,
            &AtomicBool::new(false),
            |_| {}
        )
        .is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn falls_back_from_github_to_baota_server_and_respects_skipped_version() {
        let payload = b"synthetic-creative-toolbox-archive".to_vec();
        let sha = hex::encode(Sha256::digest(&payload));

        let manifest: ReleaseManifest = serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "version": "2.1.0",
            "channel": "stable",
            "pub_date": "2026-12-10T00:00:00Z",
            "notes": "测试发布说明",
            "platforms": {
                current_platform_key(): {
                    "url": "https://github.com/Muamu925/creative-toolbox/releases/download/v2.1.0/pkg.tar.gz",
                    "mirrors": ["https://toolbox.nichuan.shop/updates/releases/v2.1.0/pkg.tar.gz"],
                    "sha256": sha,
                    "size_bytes": payload.len()
                }
            }
        }))
        .unwrap();

        let mut cfg = UpdaterConfig::default();
        assert_eq!(cfg.source_mode, UpdateSourceMode::GithubThenServer);

        let report = check_for_updates_with(&cfg, "2.0.0", false, false, |src| {
            if src.id == "github" {
                (
                    Err("连接超时".to_string()),
                    SourceProbeResult {
                        id: src.id.clone(),
                        label: src.label.clone(),
                        url: src.url.clone(),
                        priority: src.priority,
                        reachable: false,
                        latency_ms: 6000,
                        detail: Some("连接超时".to_string()),
                    },
                )
            } else {
                (
                    Ok(manifest.clone()),
                    SourceProbeResult {
                        id: src.id.clone(),
                        label: src.label.clone(),
                        url: src.url.clone(),
                        priority: src.priority,
                        reachable: true,
                        latency_ms: 42,
                        detail: Some("v2.1.0".to_string()),
                    },
                )
            }
        });

        assert!(matches!(report.status, UpdateCheckStatus::UpdateAvailable));
        assert_eq!(report.latest_version.as_deref(), Some("2.1.0"));
        assert_eq!(report.matched_source_id.as_deref(), Some("server"));
        assert_eq!(report.probes.len(), 2);
        assert_eq!(report.probes[0].id, "github");
        assert!(!report.probes[0].reachable);
        assert_eq!(report.probes[1].id, "server");
        assert!(report.probes[1].reachable);

        // Skipping 2.1.0 suppresses silent update prompt unless forced
        cfg.skipped_version = Some("2.1.0".to_string());
        let skipped = check_for_updates_with(&cfg, "2.0.0", false, false, |src| {
            (
                Ok(manifest.clone()),
                SourceProbeResult {
                    id: src.id.clone(),
                    label: src.label.clone(),
                    url: src.url.clone(),
                    priority: src.priority,
                    reachable: true,
                    latency_ms: 30,
                    detail: Some("v2.1.0".to_string()),
                },
            )
        });
        assert!(matches!(skipped.status, UpdateCheckStatus::Skipped));

        let forced = check_for_updates_with(&cfg, "2.0.0", true, false, |src| {
            (
                Ok(manifest.clone()),
                SourceProbeResult {
                    id: src.id.clone(),
                    label: src.label.clone(),
                    url: src.url.clone(),
                    priority: src.priority,
                    reachable: true,
                    latency_ms: 30,
                    detail: Some("v2.1.0".to_string()),
                },
            )
        });
        assert!(matches!(forced.status, UpdateCheckStatus::UpdateAvailable));
    }

    #[test]
    fn streams_verifies_and_rejects_tampered_or_cancelled_downloads() {
        let payload = b"creative-toolbox-verified-payload-bytes".to_vec();
        let sha = hex::encode(Sha256::digest(&payload));
        let tmp = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);

        let (path, size) = stream_and_verify_reader(
            Cursor::new(payload.clone()),
            &StreamVerifyTarget {
                total_bytes: Some(payload.len() as u64),
                source_url: "https://toolbox.nichuan.shop/updates/pkg.tar.gz",
                source_hint: "宝塔个人服务器",
                expected_sha256: &sha,
                dest_dir: tmp.path(),
                part_name: "ok.part",
            },
            &cancel,
            |_| {},
        )
        .unwrap();
        assert!(path.is_file());
        assert_eq!(size as usize, payload.len());

        // Tampered SHA-256 must fail and clean up part file
        let bad_sha = "0".repeat(64);
        let err = stream_and_verify_reader(
            Cursor::new(payload.clone()),
            &StreamVerifyTarget {
                total_bytes: Some(payload.len() as u64),
                source_url: "https://toolbox.nichuan.shop/updates/pkg.tar.gz",
                source_hint: "宝塔个人服务器",
                expected_sha256: &bad_sha,
                dest_dir: tmp.path(),
                part_name: "bad.part",
            },
            &cancel,
            |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, UpdaterError::IntegrityMismatch(_)));
        assert!(!tmp.path().join("bad.part").exists());

        // Cancelled download must abort cleanly
        cancel.store(true, Ordering::Relaxed);
        let err = stream_and_verify_reader(
            Cursor::new(payload),
            &StreamVerifyTarget {
                total_bytes: None,
                source_url: "https://toolbox.nichuan.shop/updates/pkg.tar.gz",
                source_hint: "宝塔个人服务器",
                expected_sha256: &sha,
                dest_dir: tmp.path(),
                part_name: "cancel.part",
            },
            &cancel,
            |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, UpdaterError::Cancelled));
        assert!(!tmp.path().join("cancel.part").exists());
    }
}
