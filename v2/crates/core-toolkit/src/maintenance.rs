use crate::ToolkitError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppLeftoverEntry {
    pub path: String,
    pub category: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledAppAudit {
    pub app_name: String,
    pub app_path: String,
    pub bundle_id: String,
    pub app_size_bytes: u64,
    pub leftover_bytes: u64,
    pub leftovers: Vec<AppLeftoverEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningPortEntry {
    pub pid: u32,
    pub process_name: String,
    pub user: String,
    pub protocol: String,
    pub address: String,
    pub port: u16,
    pub safe_to_stop: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrewOutdatedItem {
    pub name: String,
    pub kind: String, // "formula" | "cask"
    pub installed_version: String,
    pub current_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrewUpdateReport {
    pub brew_available: bool,
    pub outdated: Vec<BrewOutdatedItem>,
    pub checked_at: String,
    pub note: Option<String>,
}

fn measure_path_bounded(path: &Path) -> u64 {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return 0;
        }
        if meta.is_file() {
            return meta.len();
        }
    } else {
        return 0;
    }
    let mut total = 0u64;
    for entry in WalkDir::new(path)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .take(2500)
        .flatten()
    {
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

fn safe_component(s: &str) -> bool {
    !s.is_empty() && Path::new(s).file_name().is_some_and(|name| name == s)
}

/// Scans `/Applications/*.app` and locates associated user-home cache/preference/container files
/// (read-only audit inspired by Pearcleaner/PureMac, 100% original MIT implementation).
pub fn scan_installed_apps_and_leftovers() -> Result<Vec<InstalledAppAudit>, ToolkitError> {
    #[cfg(target_os = "windows")]
    {
        let Some(home) = dirs::home_dir() else {
            return Err(ToolkitError::CommandFailed(
                "无法定位用户主目录".to_string(),
            ));
        };
        let search_roots: &[(&str, &str)] = &[
            ("AppData/Local", "本地应用缓存"),
            ("AppData/Roaming", "漫游配置与缓存"),
        ];
        let protected_dirs = [
            "microsoft",
            "packages",
            "programs",
            "temp",
            "windows",
            "comms",
            "connecteddevicesplatform",
            "d3dscache",
            "elevateddiagnostics",
            "iconcache.db",
        ];
        let mut results = Vec::new();
        for (rel_root, cat_label) in search_roots {
            let base = home.join(rel_root);
            let Ok(entries) = fs::read_dir(&base) else {
                continue;
            };
            for entry in entries.flatten().take(80) {
                let cand = entry.path();
                if !cand.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let lower = name.to_ascii_lowercase();
                if !safe_component(&name)
                    || protected_dirs.iter().any(|p| *p == lower)
                    || core_cleaner::checked_home_child(&home, &cand).is_none()
                {
                    continue;
                }
                let size = measure_path_bounded(&cand);
                if size < 1024 * 1024 {
                    continue;
                }
                let path_str = cand.display().to_string();
                results.push(InstalledAppAudit {
                    app_name: name.clone(),
                    app_path: path_str.clone(),
                    bundle_id: format!("win.{rel_root}.{name}"),
                    app_size_bytes: 0,
                    leftover_bytes: size,
                    leftovers: vec![AppLeftoverEntry {
                        path: path_str,
                        category: (*cat_label).to_string(),
                        size_bytes: size,
                    }],
                });
            }
        }
        results.sort_by_key(|a| std::cmp::Reverse(a.leftover_bytes));
        Ok(results)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Ok(Vec::new())
    }

    #[cfg(target_os = "macos")]
    {
        let Some(home) = dirs::home_dir() else {
            return Err(ToolkitError::CommandFailed(
                "无法定位用户主目录".to_string(),
            ));
        };
        let mut results = Vec::new();
        let Ok(entries) = fs::read_dir("/Applications") else {
            return Ok(results);
        };

        let search_roots: &[(&str, &str)] = &[
            ("Library/Application Support", "应用支持数据"),
            ("Library/Caches", "运行缓存"),
            ("Library/Preferences", "偏好设置"),
            ("Library/Saved Application State", "窗口恢复状态"),
            ("Library/Logs", "运行日志"),
            ("Library/Containers", "沙盒容器"),
        ];

        for entry in entries.flatten().take(120) {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("app") {
                continue;
            }
            let plist = path.join("Contents/Info.plist");
            if !plist.is_file() {
                continue;
            }
            let Ok(plist::Value::Dictionary(info)) = plist::Value::from_file(plist) else {
                continue;
            };
            let field = |key: &str| {
                info.get(key)
                    .and_then(plist::Value::as_string)
                    .map(str::to_owned)
            };
            let bundle_id = field("CFBundleIdentifier").unwrap_or_default();
            if !safe_component(&bundle_id) || bundle_id.starts_with("com.apple.") {
                continue;
            }
            let app_name = field("CFBundleDisplayName")
                .or_else(|| field("CFBundleName"))
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("App")
                        .to_string()
                });

            let mut leftovers = Vec::new();
            let mut seen = BTreeSet::new();
            for (rel_root, cat_label) in search_roots {
                let base = home.join(rel_root);
                let candidates = [
                    base.join(&bundle_id),
                    base.join(format!("{bundle_id}.plist")),
                    base.join(format!("{bundle_id}.savedState")),
                    base.join(if safe_component(&app_name) {
                        &app_name
                    } else {
                        &bundle_id
                    }),
                ];
                for cand in candidates {
                    if cand.parent() != Some(base.as_path())
                        || core_cleaner::checked_home_child(&home, &cand).is_none()
                    {
                        continue;
                    }
                    let key = cand.display().to_string();
                    if !seen.insert(key.clone()) {
                        continue;
                    }
                    let size = measure_path_bounded(&cand);
                    leftovers.push(AppLeftoverEntry {
                        path: key,
                        category: (*cat_label).to_string(),
                        size_bytes: size,
                    });
                }
            }

            let leftover_bytes: u64 = leftovers.iter().map(|l| l.size_bytes).sum();
            let app_size_bytes = measure_path_bounded(&path);
            results.push(InstalledAppAudit {
                app_name,
                app_path: path.display().to_string(),
                bundle_id,
                app_size_bytes,
                leftover_bytes,
                leftovers,
            });
        }

        results.sort_by_key(|a| std::cmp::Reverse(a.leftover_bytes));
        Ok(results)
    }
}

/// Safely moves user-selected app leftover paths strictly inside `~/Library/` to `~/.Trash`.
pub fn trash_app_leftovers(paths: &[String]) -> Result<(usize, u64), ToolkitError> {
    let Some(home) = dirs::home_dir() else {
        return Err(ToolkitError::CommandFailed(
            "无法定位用户主目录".to_string(),
        ));
    };
    if paths.is_empty() {
        return Ok((0, 0));
    }
    let audited: BTreeSet<_> = scan_installed_apps_and_leftovers()?
        .into_iter()
        .flat_map(|app| {
            app.leftovers
                .into_iter()
                .map(|item| PathBuf::from(item.path))
        })
        .collect();
    let targets = validate_leftovers(&home, paths, &audited)?;
    let mut moved = 0;
    let mut freed = 0u64;
    for path in targets {
        let size = measure_path_bounded(&path);
        if core_cleaner::checked_home_child(&home.canonicalize()?, &path).is_none() {
            return Err(ToolkitError::UnsafeOperation(path.display().to_string()));
        }
        core_cleaner::trash_item(&path).map_err(|e| {
            ToolkitError::CommandFailed(format!("已移动 {moved} 项；{}：{e}", path.display()))
        })?;
        moved += 1;
        freed = freed.saturating_add(size);
    }
    Ok((moved, freed))
}

fn validate_leftovers(
    home: &Path,
    paths: &[String],
    audited: &BTreeSet<PathBuf>,
) -> Result<BTreeSet<PathBuf>, ToolkitError> {
    paths
        .iter()
        .map(|raw| {
            let p = Path::new(raw);
            core_cleaner::checked_home_child(home, p)
                .filter(|_| {
                    let allowed_depth = {
                        #[cfg(target_os = "windows")]
                        {
                            p.strip_prefix(home.join("AppData"))
                                .is_ok_and(|r| r.components().count() == 2)
                        }
                        #[cfg(not(target_os = "windows"))]
                        {
                            p.strip_prefix(home.join("Library"))
                                .is_ok_and(|r| r.components().count() == 2)
                        }
                    };
                    audited.contains(p) && allowed_depth
                })
                .ok_or_else(|| ToolkitError::UnsafeOperation(raw.clone()))
        })
        .collect()
}

const PROTECTED_PROCESSES: &[&str] = &[
    "launchd",
    "kernel_task",
    "WindowServer",
    "loginwindow",
    "mDNSResponder",
    "ControlCenter",
    "rapportd",
    "sharingd",
    "System",
    "svchost.exe",
    "lsass.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "smss.exe",
    "spoolsv.exe",
];

pub fn parse_windows_netstat_listening(
    netstat_output: &str,
    tasklist_csv: &str,
) -> Vec<ListeningPortEntry> {
    let mut pid_names = std::collections::HashMap::<u32, String>::new();
    for line in tasklist_csv.lines() {
        let cols: Vec<&str> = line.split("\",\"").collect();
        if cols.len() >= 2 {
            let name = cols[0].trim_matches('"').trim();
            if let Ok(pid) = cols[1].trim_matches('"').trim().parse::<u32>() {
                pid_names.insert(pid, name.to_string());
            }
        }
    }

    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for line in netstat_output.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 || !cols[0].eq_ignore_ascii_case("TCP") {
            continue;
        }
        if !cols[3].eq_ignore_ascii_case("LISTENING") {
            continue;
        }
        let addr_tok = cols[1];
        let Some((_, port_str)) = addr_tok.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        let Ok(pid) = cols[4].parse::<u32>() else {
            continue;
        };
        if !seen.insert((pid, port)) {
            continue;
        }
        let process_name = pid_names
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| format!("PID-{pid}"));
        let safe_to_stop = pid > 100
            && !PROTECTED_PROCESSES
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&process_name));
        entries.push(ListeningPortEntry {
            pid,
            process_name,
            user: "local".to_string(),
            protocol: "TCP".to_string(),
            address: addr_tok.to_string(),
            port,
            safe_to_stop,
        });
    }
    entries.sort_by_key(|e| e.port);
    entries
}

pub fn parse_lsof_listening_output(output: &str) -> Vec<ListeningPortEntry> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for line in output.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        let process_name = cols[0].to_string();
        let Ok(pid) = cols[1].parse::<u32>() else {
            continue;
        };
        let user = cols[2].to_string();
        let protocol = cols
            .iter()
            .find(|&&s| s == "TCP" || s == "UDP")
            .unwrap_or(&"TCP")
            .to_string();
        // Address token is typically `*:3000` or `127.0.0.1:1420` right before `(LISTEN)`
        let addr_tok = cols
            .iter()
            .rev()
            .find(|c| c.contains(':') && !c.starts_with('('))
            .copied()
            .unwrap_or("");
        let Some((_, port_str)) = addr_tok.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        if !seen.insert((pid, port)) {
            continue;
        }
        let safe_to_stop =
            pid > 100 && !PROTECTED_PROCESSES.contains(&process_name.as_str()) && user != "root";
        entries.push(ListeningPortEntry {
            pid,
            process_name,
            user,
            protocol,
            address: addr_tok.to_string(),
            port,
            safe_to_stop,
        });
    }
    entries.sort_by_key(|e| e.port);
    entries
}

pub fn list_listening_ports() -> Result<Vec<ListeningPortEntry>, ToolkitError> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("/usr/sbin/lsof")
            .args(["-iTCP", "-sTCP:LISTEN", "-nP"])
            .output()?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(parse_lsof_listening_output(&stdout))
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let netstat = Command::new("netstat")
            .args(["-ano", "-p", "TCP"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        let tasklist = Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let stdout = String::from_utf8_lossy(&netstat.stdout);
        Ok(parse_windows_netstat_listening(&stdout, &tasklist))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Ok(Vec::new())
    }
}

pub fn stop_user_port_process(pid: u32) -> Result<(), ToolkitError> {
    if pid <= 100 || pid == std::process::id() {
        return Err(ToolkitError::UnsafeOperation(
            "禁止终止系统关键进程或当前工具箱自身".to_string(),
        ));
    }
    #[cfg(target_os = "macos")]
    {
        let entries = list_listening_ports()?;
        if !entries
            .iter()
            .any(|entry| entry.pid == pid && entry.safe_to_stop)
        {
            return Err(ToolkitError::UnsafeOperation(
                "进程已退出、未监听或属于受保护进程".into(),
            ));
        }
        let status = Command::new("/bin/kill")
            .args(["-TERM", &pid.to_string()])
            .status()?;
        if !status.success() {
            return Err(ToolkitError::CommandFailed(format!(
                "结束进程 PID {pid} 失败（可能无权限或进程已退出）"
            )));
        }
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let entries = list_listening_ports()?;
        if !entries
            .iter()
            .any(|entry| entry.pid == pid && entry.safe_to_stop)
        {
            return Err(ToolkitError::UnsafeOperation(
                "进程已退出、未监听或属于受保护进程".into(),
            ));
        }
        let status = Command::new("taskkill")
            .args(["/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if !status.success() {
            return Err(ToolkitError::CommandFailed(format!(
                "结束进程 PID {pid} 失败（可能无权限或进程已退出）"
            )));
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = pid;
        Err(ToolkitError::UnsupportedPlatform(
            "端口进程终止当前支持 macOS 与 Windows".to_string(),
        ))
    }
}

#[cfg(not(target_os = "windows"))]
#[derive(Deserialize)]
struct BrewOutdatedJson {
    #[serde(default)]
    formulae: Vec<BrewFormulaRaw>,
    #[serde(default)]
    casks: Vec<BrewCaskRaw>,
}

#[cfg(not(target_os = "windows"))]
#[derive(Deserialize)]
struct BrewFormulaRaw {
    name: String,
    #[serde(default)]
    installed_versions: Vec<String>,
    #[serde(default)]
    current_version: String,
}

#[cfg(not(target_os = "windows"))]
#[derive(Deserialize)]
struct BrewCaskRaw {
    name: String,
    #[serde(default)]
    installed_versions: Vec<String>,
    #[serde(default)]
    current_version: String,
}

pub fn parse_winget_upgrade_output(output: &str) -> Vec<BrewOutdatedItem> {
    let mut items = Vec::new();
    let mut after_sep = false;
    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("---") || line.starts_with("───") {
            after_sep = true;
            continue;
        }
        if !after_sep {
            continue;
        }
        // Lines look like: "Node.js   OpenJS.NodeJS   20.11.0   22.12.0   winget"
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        if cols[0].chars().all(|c| c.is_ascii_digit()) {
            continue; // summary line like "3 upgrades available."
        }
        let last = cols[cols.len() - 1];
        let (installed, current) = if last.eq_ignore_ascii_case("winget") && cols.len() >= 5 {
            (cols[cols.len() - 3], cols[cols.len() - 2])
        } else {
            (cols[cols.len() - 2], cols[cols.len() - 1])
        };
        if !installed.chars().any(|c| c.is_ascii_digit())
            || !current.chars().any(|c| c.is_ascii_digit())
        {
            continue;
        }
        let name_end = if last.eq_ignore_ascii_case("winget") && cols.len() >= 5 {
            cols.len() - 4
        } else {
            cols.len() - 3
        };
        let name = if name_end > 0 {
            cols[..name_end].join(" ")
        } else {
            cols[0].to_string()
        };
        items.push(BrewOutdatedItem {
            name,
            kind: "winget".to_string(),
            installed_version: installed.to_string(),
            current_version: current.to_string(),
        });
    }
    items
}

pub fn check_brew_updates() -> BrewUpdateReport {
    let checked_at = chrono::Utc::now().to_rfc3339();

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let Ok(out) = Command::new("winget")
            .args(["upgrade", "--accept-source-agreements"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            return BrewUpdateReport {
                brew_available: false,
                outdated: Vec::new(),
                checked_at,
                note: Some("未检测到 Windows Winget 或当前处于离线环境".to_string()),
            };
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let outdated = parse_winget_upgrade_output(&text);
        BrewUpdateReport {
            brew_available: true,
            outdated,
            checked_at,
            note: None,
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let brew_bins = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew", "brew"];
        let mut found_out = None;
        for bin in brew_bins {
            if let Ok(out) = Command::new(bin).args(["outdated", "--json=v2"]).output() {
                if out.status.success() {
                    found_out = Some(out.stdout);
                    break;
                }
            }
        }
        let Some(bytes) = found_out else {
            return BrewUpdateReport {
                brew_available: false,
                outdated: Vec::new(),
                checked_at,
                note: Some("未检测到 Homebrew 或当前处于离线环境".to_string()),
            };
        };

        let Ok(parsed) = serde_json::from_slice::<BrewOutdatedJson>(&bytes) else {
            return BrewUpdateReport {
                brew_available: true,
                outdated: Vec::new(),
                checked_at,
                note: Some("解析 Homebrew 更新列表失败".to_string()),
            };
        };

        let mut outdated = Vec::new();
        for f in parsed.formulae {
            outdated.push(BrewOutdatedItem {
                name: f.name,
                kind: "formula".to_string(),
                installed_version: f.installed_versions.first().cloned().unwrap_or_default(),
                current_version: f.current_version,
            });
        }
        for c in parsed.casks {
            outdated.push(BrewOutdatedItem {
                name: c.name,
                kind: "cask".to_string(),
                installed_version: c.installed_versions.first().cloned().unwrap_or_default(),
                current_version: c.current_version,
            });
        }
        BrewUpdateReport {
            brew_available: true,
            outdated,
            checked_at,
            note: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftover_selections_must_still_be_in_the_catalog() {
        let home = tempfile::tempdir().unwrap();
        #[cfg(target_os = "windows")]
        let cache = home.path().join("AppData/Local/TestApp");
        #[cfg(not(target_os = "windows"))]
        let cache = home.path().join("Library/Caches/app");
        fs::create_dir_all(&cache).unwrap();
        let selected = cache.display().to_string();
        assert!(validate_leftovers(
            home.path(),
            std::slice::from_ref(&selected),
            &BTreeSet::new()
        )
        .is_err());
        let audited = BTreeSet::from([cache]);
        assert_eq!(
            validate_leftovers(home.path(), &[selected.clone(), selected], &audited)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn parses_lsof_listening_ports_and_marks_protected_processes() {
        let sample = "\
COMMAND   PID USER   FD   TYPE             DEVICE SIZE/OFF NODE NAME
rapportd  512 yyh    4u  IPv4 0x1234           0t0  TCP *:49152 (LISTEN)
node     8210 yyh   22u  IPv6 0x5678           0t0  TCP [::1]:1420 (LISTEN)
launchd     1 root  10u  IPv4 0x9999           0t0  TCP *:80 (LISTEN)
";
        let ports = parse_lsof_listening_output(sample);
        assert_eq!(ports.len(), 3);
        assert_eq!(ports[0].port, 80);
        assert!(!ports[0].safe_to_stop);
        assert_eq!(ports[1].port, 1420);
        assert!(ports[1].safe_to_stop);
        assert_eq!(ports[2].port, 49152);
        assert!(!ports[2].safe_to_stop);
    }

    #[test]
    fn parses_windows_netstat_and_winget_outputs() {
        let netstat = "\
Active Connections

  Proto  Local Address          Foreign Address        State           PID
  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       980
  TCP    127.0.0.1:5173         0.0.0.0:0              LISTENING       14200
  TCP    [::1]:8080             [::]:0                 LISTENING       4
";
        let tasklist = "\
\"svchost.exe\",\"980\",\"Services\",\"0\",\"12,000 K\"
\"node.exe\",\"14200\",\"Console\",\"1\",\"85,000 K\"
\"System\",\"4\",\"Services\",\"0\",\"144 K\"
";
        let ports = parse_windows_netstat_listening(netstat, tasklist);
        assert_eq!(ports.len(), 3);
        assert_eq!(ports[0].port, 135);
        assert!(!ports[0].safe_to_stop);
        assert_eq!(ports[1].port, 5173);
        assert_eq!(ports[1].process_name, "node.exe");
        assert!(ports[1].safe_to_stop);
        assert_eq!(ports[2].port, 8080);
        assert!(!ports[2].safe_to_stop);

        let winget = "\
Name            Id                  Version   Available Source
--------------------------------------------------------------
Node.js         OpenJS.NodeJS       20.11.0   22.12.0   winget
Git             Git.Git             2.45.0    2.47.1    winget
2 upgrades available.
";
        let pkgs = parse_winget_upgrade_output(winget);
        assert_eq!(pkgs.len(), 2);
        assert_eq!(pkgs[0].name, "Node.js");
        assert_eq!(pkgs[0].installed_version, "20.11.0");
        assert_eq!(pkgs[0].current_version, "22.12.0");
        assert_eq!(pkgs[1].name, "Git");
    }
}
