use crate::profile::{
    to_posix_tz_value, AppTargetKind, HookApprovalRecord, HookSpec, LauncherProfile,
    LinkedAccountTool,
};
use crate::LauncherError;
use chrono::Utc;
use core_plugin::storage;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::time::timeout;

const HOOK_LOG_LIMIT: usize = 32 * 1024;
const IP_RESPONSE_LIMIT: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookPreflight {
    pub executable_path: String,
    pub args: Vec<String>,
    pub executable_sha256: String,
    pub fingerprint: String,
    pub already_approved: bool,
    pub requires_approval: bool,
    pub changed_since_last_approval: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchPlan {
    pub profile_id: String,
    pub profile_name: String,
    pub app_kind: AppTargetKind,
    pub resolved_target: String,
    pub args: Vec<String>,
    pub working_dir: Option<String>,
    pub isolated_data_dir: Option<String>,
    pub injected_env: BTreeMap<String, String>,
    pub linked_tool: LinkedAccountTool,
    pub linked_profile_ref: Option<String>,
    pub hook_check: Option<HookPreflight>,
    pub warnings: Vec<String>,
    pub plan_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchReceipt {
    pub profile_id: String,
    pub resolved_target: String,
    pub pid: Option<u32>,
    pub injected_env_keys: Vec<String>,
    pub hook_executed: bool,
    pub hook_stdout: Option<String>,
    pub hook_stderr: Option<String>,
    pub launched_at: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicIpTimezoneHint {
    pub ip: String,
    pub timezone: String,
    pub country: Option<String>,
    pub city: Option<String>,
}

fn compute_file_sha256(path: &Path) -> Result<String, LauncherError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn sha256_json<T: Serialize>(value: &T) -> Result<String, LauncherError> {
    let serialized = serde_json::to_vec(value)
        .map_err(|e| LauncherError::InvalidInput(format!("序列化摘要失败：{e}")))?;
    Ok(hex::encode(Sha256::digest(serialized)))
}

fn resolve_target_path(profile: &LauncherProfile) -> Result<PathBuf, LauncherError> {
    let raw = profile.target.trim();
    match profile.app_kind {
        AppTargetKind::MacosApp => {
            #[cfg(not(target_os = "macos"))]
            {
                Err(LauncherError::UnsupportedPlatform(
                    "macOS .app 档案仅支持在 macOS 上运行".into(),
                ))
            }
            #[cfg(target_os = "macos")]
            {
                let p = Path::new(raw);
                if !p.is_dir() || !p.join("Contents").join("Info.plist").is_file() {
                    return Err(LauncherError::NotFound(format!(
                        "macOS 应用包无效或不存在：{raw}"
                    )));
                }
                Ok(p.canonicalize()?)
            }
        }
        AppTargetKind::WindowsMsix => {
            #[cfg(not(target_os = "windows"))]
            {
                Err(LauncherError::UnsupportedPlatform(
                    "Windows Store / MSIX 档案仅支持在 Windows 上运行".into(),
                ))
            }
            #[cfg(target_os = "windows")]
            {
                Ok(PathBuf::from(raw))
            }
        }
        AppTargetKind::WindowsExe | AppTargetKind::Cli => {
            let p = Path::new(raw);
            if !p.is_file() {
                return Err(LauncherError::NotFound(format!(
                    "目标可执行文件不存在：{raw}"
                )));
            }
            Ok(p.canonicalize()?)
        }
    }
}

fn validate_hook_executable(raw_path: &str) -> Result<PathBuf, LauncherError> {
    let path = Path::new(raw_path.trim());
    let meta = fs::symlink_metadata(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            LauncherError::NotFound(format!("Hook 可执行文件不存在：{raw_path}"))
        } else {
            LauncherError::Io(e)
        }
    })?;
    if storage::is_link(&meta) {
        return Err(LauncherError::InvalidInput(
            "出于安全策略，Hook 可执行文件不能是符号链接".into(),
        ));
    }
    if !meta.is_file() {
        return Err(LauncherError::InvalidInput(
            "Hook 目标必须是一个普通文件".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err(LauncherError::InvalidInput(format!(
                "Hook 文件缺少可执行权限：{raw_path}"
            )));
        }
    }
    Ok(path.canonicalize()?)
}

fn build_hook_preflight(
    profile: &LauncherProfile,
    hook: &HookSpec,
    resolved_target: &str,
    approvals: &BTreeMap<String, HookApprovalRecord>,
) -> Result<HookPreflight, LauncherError> {
    let canonical = validate_hook_executable(&hook.executable)?;
    let executable_path = canonical.to_string_lossy().to_string();
    let executable_sha256 = compute_file_sha256(&canonical)?;
    let fingerprint = sha256_json(&(
        &executable_path,
        &hook.args,
        resolved_target,
        &executable_sha256,
    ))?;

    let existing = approvals.get(&profile.id);
    let already_approved = existing.is_some_and(|rec| rec.fingerprint == fingerprint);
    let changed_since_last_approval = existing.is_some_and(|rec| rec.fingerprint != fingerprint);

    Ok(HookPreflight {
        executable_path,
        args: hook.args.clone(),
        executable_sha256,
        fingerprint,
        already_approved,
        requires_approval: !already_approved,
        changed_since_last_approval,
    })
}

pub fn preflight(
    profile: &LauncherProfile,
    approvals: &BTreeMap<String, HookApprovalRecord>,
) -> Result<LaunchPlan, LauncherError> {
    profile.validate()?;
    let resolved = resolve_target_path(profile)?;
    let resolved_target = resolved.to_string_lossy().to_string();

    if let Some(wd) = profile
        .working_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !Path::new(wd).is_dir() {
            return Err(LauncherError::NotFound(format!("工作目录不存在：{wd}")));
        }
    }

    let mut injected_env = BTreeMap::new();
    injected_env.insert("TZ".into(), to_posix_tz_value(&profile.timezone)?);
    if let Some(locale) = profile
        .locale
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        injected_env.insert("LANG".into(), locale.to_string());
    }
    if let Some(proxy) = profile
        .proxy_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        injected_env.insert("HTTP_PROXY".into(), proxy.to_string());
        injected_env.insert("HTTPS_PROXY".into(), proxy.to_string());
        injected_env.insert("ALL_PROXY".into(), proxy.to_string());
    }
    for (k, v) in &profile.env_overrides {
        injected_env.insert(k.clone(), v.clone());
    }

    let mut warnings = Vec::new();
    let hook_check = match &profile.hook {
        Some(hook) => {
            let check = build_hook_preflight(profile, hook, &resolved_target, approvals)?;
            if check.changed_since_last_approval {
                warnings.push(
                    "启动前 Hook 文件内容、参数或目标程序已发生变化，必须重新确认后才能执行".into(),
                );
            } else if check.requires_approval {
                warnings.push("首次运行该启动前 Hook，需核对路径与 SHA-256 指纹后授权".into());
            }
            Some(check)
        }
        None => None,
    };

    if profile.linked_tool != LinkedAccountTool::None
        && profile
            .linked_profile_ref
            .as_deref()
            .is_none_or(|s| s.trim().is_empty())
    {
        warnings.push("已启用切号工具联动，但未填写关联配置档案或实例标识".into());
    }

    let plan_digest = sha256_json(&(
        &profile.id,
        &resolved_target,
        &profile.args,
        &injected_env,
        &hook_check.as_ref().map(|h| &h.fingerprint),
    ))?;

    Ok(LaunchPlan {
        profile_id: profile.id.clone(),
        profile_name: profile.name.clone(),
        app_kind: profile.app_kind,
        resolved_target,
        args: profile.args.clone(),
        working_dir: profile
            .working_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        isolated_data_dir: profile
            .isolated_data_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        injected_env,
        linked_tool: profile.linked_tool,
        linked_profile_ref: profile.linked_profile_ref.clone(),
        hook_check,
        warnings,
        plan_digest,
    })
}

async fn drain_bounded(mut pipe: impl AsyncRead + Unpin) -> io::Result<String> {
    let mut kept = Vec::new();
    let mut buf = [0u8; 4096];
    let mut truncated = false;
    loop {
        let n = pipe.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        let take = n.min(HOOK_LOG_LIMIT - kept.len());
        kept.extend_from_slice(&buf[..take]);
        truncated |= take < n;
    }
    let mut log = String::from_utf8_lossy(&kept).into_owned();
    if truncated {
        log.push_str("\n[日志已截断]");
    }
    Ok(log)
}

async fn run_hook_subprocess(
    exe: &Path,
    args: &[String],
    env: &BTreeMap<String, String>,
    working_dir: Option<&str>,
    limit: Duration,
) -> Result<(ExitStatus, String, String), LauncherError> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .envs(env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(wd) = working_dir {
        cmd.current_dir(wd);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| LauncherError::HookFailed(format!("无法启动 Hook 进程：{e}")))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let wait_fut =
        futures_util::future::try_join3(child.wait(), drain_bounded(stdout), drain_bounded(stderr));
    match timeout(limit, wait_fut).await {
        Ok(Ok(tuple)) => Ok(tuple),
        Ok(Err(err)) => Err(LauncherError::HookFailed(format!(
            "等待 Hook 进程失败：{err}"
        ))),
        Err(_) => {
            let _ = child.start_kill();
            let _ = child.wait().await;
            Err(LauncherError::HookFailed(format!(
                "启动前 Hook 执行超时（超过 {} 秒），已中止目标应用启动",
                limit.as_secs()
            )))
        }
    }
}

fn execute_hook_blocking(
    hook_check: &HookPreflight,
    timeout_secs: u64,
    plan: &LaunchPlan,
) -> Result<(String, String), LauncherError> {
    let hook_path = Path::new(&hook_check.executable_path);
    // 二次校验防止 preflight 与执行瞬间之间文件被替换
    let live_sha = compute_file_sha256(hook_path)?;
    if live_sha != hook_check.executable_sha256 {
        return Err(LauncherError::HookApprovalRequired {
            fingerprint: hook_check.fingerprint.clone(),
            reason: "Hook 文件摘要在执行前发生变化，请重新预检确认".into(),
        });
    }

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| LauncherError::HookFailed(e.to_string()))?;

    let (status, stdout, stderr) = rt.block_on(run_hook_subprocess(
        hook_path,
        &hook_check.args,
        &plan.injected_env,
        plan.working_dir.as_deref(),
        Duration::from_secs(timeout_secs),
    ))?;

    if !status.success() {
        return Err(LauncherError::HookFailed(format!(
            "退出码 {:?}{}",
            status.code(),
            if stderr.trim().is_empty() {
                String::new()
            } else {
                format!("：{stderr}")
            }
        )));
    }
    Ok((stdout, stderr))
}

pub fn launch(
    profile: &LauncherProfile,
    approve_hook_fingerprint: Option<&str>,
    approvals: &mut BTreeMap<String, HookApprovalRecord>,
) -> Result<LaunchReceipt, LauncherError> {
    let plan = preflight(profile, approvals)?;

    let mut hook_executed = false;
    let mut hook_stdout = None;
    let mut hook_stderr = None;

    if let (Some(hook_spec), Some(hook_check)) = (&profile.hook, &plan.hook_check) {
        let approved = hook_check.already_approved
            || approve_hook_fingerprint.is_some_and(|fp| fp.trim() == hook_check.fingerprint);
        if !approved {
            let reason = if hook_check.changed_since_last_approval {
                "Hook 文件内容、参数或目标应用已变更，需要重新确认后执行".to_string()
            } else {
                "首次执行启动前 Hook 需要确认其 SHA-256 指纹".to_string()
            };
            return Err(LauncherError::HookApprovalRequired {
                fingerprint: hook_check.fingerprint.clone(),
                reason,
            });
        }

        let (out, err) = execute_hook_blocking(hook_check, hook_spec.timeout_secs, &plan)?;
        hook_executed = true;
        hook_stdout = if out.is_empty() { None } else { Some(out) };
        hook_stderr = if err.is_empty() { None } else { Some(err) };

        approvals.insert(
            profile.id.clone(),
            HookApprovalRecord {
                profile_id: profile.id.clone(),
                executable_path: hook_check.executable_path.clone(),
                args: hook_check.args.clone(),
                executable_sha256: hook_check.executable_sha256.clone(),
                fingerprint: hook_check.fingerprint.clone(),
                approved_at: Utc::now().to_rfc3339(),
            },
        );
    }

    if let Some(dir) = &plan.isolated_data_dir {
        fs::create_dir_all(dir)?;
    }

    let pid = spawn_target_process(&plan)?;

    Ok(LaunchReceipt {
        profile_id: plan.profile_id,
        resolved_target: plan.resolved_target,
        pid,
        injected_env_keys: plan.injected_env.keys().cloned().collect(),
        hook_executed,
        hook_stdout,
        hook_stderr,
        launched_at: Utc::now().to_rfc3339(),
        warnings: plan.warnings,
    })
}

fn spawn_target_process(plan: &LaunchPlan) -> Result<Option<u32>, LauncherError> {
    match plan.app_kind {
        AppTargetKind::MacosApp => {
            #[cfg(target_os = "macos")]
            {
                let mut cmd = std::process::Command::new("/usr/bin/open");
                cmd.arg("-n").arg("-a").arg(&plan.resolved_target);
                for (k, v) in &plan.injected_env {
                    cmd.arg("--env").arg(format!("{k}={v}"));
                }
                if !plan.args.is_empty() {
                    cmd.arg("--args").args(&plan.args);
                }
                if let Some(wd) = &plan.working_dir {
                    cmd.current_dir(wd);
                }
                let child = cmd.stdin(Stdio::null()).spawn().map_err(|e| {
                    LauncherError::LaunchFailed(format!("拉起 macOS 应用失败：{e}"))
                })?;
                Ok(Some(child.id()))
            }
            #[cfg(not(target_os = "macos"))]
            {
                Err(LauncherError::UnsupportedPlatform(
                    "macOS .app 仅支持在 macOS 启动".into(),
                ))
            }
        }
        AppTargetKind::Cli | AppTargetKind::WindowsExe => {
            let mut cmd = std::process::Command::new(&plan.resolved_target);
            cmd.args(&plan.args)
                .envs(&plan.injected_env)
                .stdin(Stdio::null());
            if let Some(wd) = &plan.working_dir {
                cmd.current_dir(wd);
            }
            let child = cmd
                .spawn()
                .map_err(|e| LauncherError::LaunchFailed(format!("拉起进程失败：{e}")))?;
            Ok(Some(child.id()))
        }
        AppTargetKind::WindowsMsix => Err(LauncherError::UnsupportedPlatform(
            "Windows MSIX 激活暂仅支持 Windows".into(),
        )),
    }
}

pub fn probe_public_ip_timezone() -> Result<PublicIpTimezoneHint, LauncherError> {
    #[derive(Deserialize)]
    struct IpWhoResp {
        success: Option<bool>,
        ip: Option<String>,
        country: Option<String>,
        city: Option<String>,
        timezone: Option<IpWhoTz>,
        message: Option<String>,
    }
    #[derive(Deserialize)]
    struct IpWhoTz {
        id: Option<String>,
    }

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(6))
        .https_only(true)
        .build()
        .map_err(|e| LauncherError::Network(e.to_string()))?;

    let mut resp = client
        .get("https://ipwho.is/")
        .send()
        .map_err(|e| LauncherError::Network(format!("请求公网 IP 接口失败：{e}")))?;
    if !resp.status().is_success() {
        return Err(LauncherError::Network(format!(
            "公网 IP 接口返回状态码 {}",
            resp.status()
        )));
    }

    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = resp
            .read(&mut chunk)
            .map_err(|e| LauncherError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        if buf.len() + n > IP_RESPONSE_LIMIT {
            return Err(LauncherError::Network(
                "公网 IP 接口响应超出大小限制".into(),
            ));
        }
        buf.extend_from_slice(&chunk[..n]);
    }

    let parsed: IpWhoResp = serde_json::from_slice(&buf)
        .map_err(|e| LauncherError::Network(format!("解析公网 IP 响应失败：{e}")))?;
    if parsed.success == Some(false) {
        return Err(LauncherError::Network(
            parsed
                .message
                .unwrap_or_else(|| "公网 IP 服务返回查询失败".into()),
        ));
    }

    let ip = parsed
        .ip
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| LauncherError::Network("响应中缺少公网 IP".into()))?;
    let tz = parsed
        .timezone
        .and_then(|t| t.id)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| LauncherError::Network("响应中缺少时区标识".into()))?;
    crate::profile::validate_timezone(&tz)?;

    Ok(PublicIpTimezoneHint {
        ip,
        timezone: tz,
        country: parsed.country,
        city: parsed.city,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::thread;
    use tempfile::tempdir;

    fn write_executable_script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, body).unwrap();
        let mut perms = fs::metadata(&p).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&p, perms).unwrap();
        p
    }

    fn wait_for_file(path: &Path) -> String {
        for _ in 0..40 {
            if let Ok(text) = fs::read_to_string(path) {
                if !text.is_empty() {
                    return text;
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("超时未观察到子进程写出文件：{}", path.display());
    }

    #[test]
    fn launches_child_with_isolated_timezone_and_env() {
        let tmp = tempdir().unwrap();
        let out_file = tmp.path().join("child-env.txt");
        let target_script = write_executable_script(
            tmp.path(),
            "record-env.sh",
            &format!(
                "#!/bin/sh\nprintf '%s|%s' \"$TZ\" \"$MY_VAR\" > \"{}\"\n",
                out_file.display()
            ),
        );
        let isolated = tmp.path().join("app-data");

        let profile = LauncherProfile {
            schema_version: 1,
            id: "tz-cli-test".into(),
            name: "时区注入实测".into(),
            target: target_script.to_string_lossy().to_string(),
            app_kind: AppTargetKind::Cli,
            args: vec![],
            working_dir: Some(tmp.path().to_string_lossy().to_string()),
            timezone: "America/Phoenix".into(),
            locale: None,
            proxy_url: None,
            isolated_data_dir: Some(isolated.to_string_lossy().to_string()),
            env_overrides: BTreeMap::from([("MY_VAR".into(), "ok42".into())]),
            linked_tool: LinkedAccountTool::None,
            linked_profile_ref: None,
            hook: None,
            notes: None,
        };

        let mut approvals = BTreeMap::new();
        let receipt = launch(&profile, None, &mut approvals).unwrap();
        assert!(receipt.pid.is_some());
        assert!(!receipt.hook_executed);
        assert!(isolated.is_dir());

        let observed = wait_for_file(&out_file);
        assert_eq!(observed, "America/Phoenix|ok42");
        assert_ne!(std::env::var("TZ").ok().as_deref(), Some("America/Phoenix"));
    }

    #[test]
    fn enforces_hook_approval_fingerprint_and_reprompts_on_modification() {
        let tmp = tempdir().unwrap();
        let hook_marker = tmp.path().join("hook-ran.txt");
        let target_marker = tmp.path().join("target-ran.txt");

        let hook_script = write_executable_script(
            tmp.path(),
            "pre-hook.sh",
            &format!("#!/bin/sh\necho hook-ok > \"{}\"\n", hook_marker.display()),
        );
        let target_script = write_executable_script(
            tmp.path(),
            "run-app.sh",
            &format!("#!/bin/sh\necho app-ok > \"{}\"\n", target_marker.display()),
        );

        let profile = LauncherProfile {
            schema_version: 1,
            id: "hook-guard-test".into(),
            name: "Hook 指纹校验".into(),
            target: target_script.to_string_lossy().to_string(),
            app_kind: AppTargetKind::Cli,
            args: vec![],
            working_dir: None,
            timezone: "UTC+08:00".into(),
            locale: None,
            proxy_url: None,
            isolated_data_dir: None,
            env_overrides: BTreeMap::new(),
            linked_tool: LinkedAccountTool::CockpitTools,
            linked_profile_ref: Some("work".into()),
            hook: Some(HookSpec {
                executable: hook_script.to_string_lossy().to_string(),
                args: vec!["--sync".into()],
                timeout_secs: 5,
            }),
            notes: None,
        };

        let mut approvals = BTreeMap::new();
        let plan = preflight(&profile, &approvals).unwrap();
        let check = plan.hook_check.as_ref().unwrap();
        assert!(check.requires_approval);
        assert!(!check.already_approved);

        // 未携带指纹直接启动必须被拦截
        let err = launch(&profile, None, &mut approvals).unwrap_err();
        assert!(matches!(err, LauncherError::HookApprovalRequired { .. }));
        assert!(!hook_marker.exists());
        assert!(!target_marker.exists());

        // 传入匹配指纹授权后成功执行并保存授权记录
        let receipt = launch(&profile, Some(&check.fingerprint), &mut approvals).unwrap();
        assert!(receipt.hook_executed);
        assert!(approvals.contains_key("hook-guard-test"));
        assert_eq!(wait_for_file(&hook_marker).trim(), "hook-ok");
        assert_eq!(wait_for_file(&target_marker).trim(), "app-ok");

        // 再次启动（未改文件）无需重复传入指纹
        fs::remove_file(&target_marker).unwrap();
        let receipt2 = launch(&profile, None, &mut approvals).unwrap();
        assert!(receipt2.hook_executed);
        assert_eq!(wait_for_file(&target_marker).trim(), "app-ok");

        // 修改 Hook 文件 1 个字节后必须再次拦截并要求重新确认
        fs::write(
            &hook_script,
            format!(
                "#!/bin/sh\necho hook-modified > \"{}\"\n",
                hook_marker.display()
            ),
        )
        .unwrap();
        fs::remove_file(&target_marker).unwrap();

        let plan_after = preflight(&profile, &approvals).unwrap();
        assert!(
            plan_after
                .hook_check
                .as_ref()
                .unwrap()
                .changed_since_last_approval
        );
        let err_modified = launch(&profile, None, &mut approvals).unwrap_err();
        assert!(matches!(
            err_modified,
            LauncherError::HookApprovalRequired { .. }
        ));
        assert!(!target_marker.exists());
    }

    #[test]
    fn aborts_target_launch_when_hook_fails_or_times_out() {
        let tmp = tempdir().unwrap();
        let target_marker = tmp.path().join("target-should-not-exist.txt");

        let failing_hook =
            write_executable_script(tmp.path(), "fail-hook.sh", "#!/bin/sh\nexit 2\n");
        let slow_hook = write_executable_script(tmp.path(), "slow-hook.sh", "#!/bin/sh\nsleep 5\n");
        let target_script = write_executable_script(
            tmp.path(),
            "target.sh",
            &format!("#!/bin/sh\necho ran > \"{}\"\n", target_marker.display()),
        );

        let mut profile = LauncherProfile {
            schema_version: 1,
            id: "hook-fail-test".into(),
            name: "Hook 失败阻断".into(),
            target: target_script.to_string_lossy().to_string(),
            app_kind: AppTargetKind::Cli,
            args: vec![],
            working_dir: None,
            timezone: "Asia/Tokyo".into(),
            locale: None,
            proxy_url: None,
            isolated_data_dir: None,
            env_overrides: BTreeMap::new(),
            linked_tool: LinkedAccountTool::None,
            linked_profile_ref: None,
            hook: Some(HookSpec {
                executable: failing_hook.to_string_lossy().to_string(),
                args: vec![],
                timeout_secs: 5,
            }),
            notes: None,
        };

        let mut approvals = BTreeMap::new();
        let fp1 = preflight(&profile, &approvals)
            .unwrap()
            .hook_check
            .unwrap()
            .fingerprint;
        let err1 = launch(&profile, Some(&fp1), &mut approvals).unwrap_err();
        assert!(matches!(err1, LauncherError::HookFailed(_)));
        assert!(!target_marker.exists());

        profile.hook = Some(HookSpec {
            executable: slow_hook.to_string_lossy().to_string(),
            args: vec![],
            timeout_secs: 1,
        });
        let fp2 = preflight(&profile, &approvals)
            .unwrap()
            .hook_check
            .unwrap()
            .fingerprint;
        let err2 = launch(&profile, Some(&fp2), &mut approvals).unwrap_err();
        assert!(matches!(err2, LauncherError::HookFailed(msg) if msg.contains("超时")));
        assert!(!target_marker.exists());
    }

    #[test]
    fn rejects_symlink_hook_executable() {
        let tmp = tempdir().unwrap();
        let real_hook = write_executable_script(tmp.path(), "real.sh", "#!/bin/sh\nexit 0\n");
        let link_hook = tmp.path().join("link.sh");
        std::os::unix::fs::symlink(&real_hook, &link_hook).unwrap();
        let target_script = write_executable_script(tmp.path(), "app.sh", "#!/bin/sh\nexit 0\n");

        let profile = LauncherProfile {
            schema_version: 1,
            id: "symlink-hook".into(),
            name: "符号链接拦截".into(),
            target: target_script.to_string_lossy().to_string(),
            app_kind: AppTargetKind::Cli,
            args: vec![],
            working_dir: None,
            timezone: "UTC".into(),
            locale: None,
            proxy_url: None,
            isolated_data_dir: None,
            env_overrides: BTreeMap::new(),
            linked_tool: LinkedAccountTool::None,
            linked_profile_ref: None,
            hook: Some(HookSpec {
                executable: link_hook.to_string_lossy().to_string(),
                args: vec![],
                timeout_secs: 5,
            }),
            notes: None,
        };

        let err = preflight(&profile, &BTreeMap::new()).unwrap_err();
        assert!(matches!(err, LauncherError::InvalidInput(_)));
    }

    #[test]
    fn preflight_detects_missing_target_wrong_platform_and_plan_digest_changes() {
        let tmp = tempdir().unwrap();
        let missing = LauncherProfile {
            schema_version: 1,
            id: "missing-target".into(),
            name: "缺失目标".into(),
            target: tmp.path().join("nope").to_string_lossy().to_string(),
            app_kind: AppTargetKind::Cli,
            args: vec![],
            working_dir: None,
            timezone: "UTC".into(),
            locale: None,
            proxy_url: None,
            isolated_data_dir: None,
            env_overrides: BTreeMap::new(),
            linked_tool: LinkedAccountTool::None,
            linked_profile_ref: None,
            hook: None,
            notes: None,
        };
        assert!(matches!(
            preflight(&missing, &BTreeMap::new()),
            Err(LauncherError::NotFound(_))
        ));

        let msix = LauncherProfile {
            app_kind: AppTargetKind::WindowsMsix,
            target: "OpenAI.Codex_8wekyb3d8bbwe!App".into(),
            ..missing
        };
        #[cfg(not(target_os = "windows"))]
        assert!(matches!(
            preflight(&msix, &BTreeMap::new()),
            Err(LauncherError::UnsupportedPlatform(_))
        ));

        let real_bin = write_executable_script(tmp.path(), "real-app.sh", "#!/bin/sh\nexit 0\n");
        let mut ok_profile = LauncherProfile {
            app_kind: AppTargetKind::Cli,
            target: real_bin.to_string_lossy().to_string(),
            ..msix
        };
        let p1 = preflight(&ok_profile, &BTreeMap::new()).unwrap();
        ok_profile.timezone = "Asia/Tokyo".into();
        let p2 = preflight(&ok_profile, &BTreeMap::new()).unwrap();
        assert_ne!(p1.plan_digest, p2.plan_digest);
    }
}
