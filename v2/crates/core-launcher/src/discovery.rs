use crate::profile::{AppTargetKind, LinkedAccountTool};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredApp {
    pub name: String,
    pub path: String,
    pub app_kind: AppTargetKind,
    pub bundle_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedToolStatus {
    pub tool: LinkedAccountTool,
    pub name: String,
    pub installed: bool,
    pub app_path: Option<String>,
    pub config_dir: Option<String>,
    /// 仅包含非敏感子目录名（如档案/实例名称），严禁读取凭据或 Token 文件内容。
    pub profile_hints: Vec<String>,
}

pub fn discover_local_apps() -> Vec<DiscoveredApp> {
    #[cfg(target_os = "macos")]
    {
        let mut roots = vec![PathBuf::from("/Applications")];
        if let Ok(home) = env::var("HOME") {
            roots.push(PathBuf::from(home).join("Applications"));
        }
        discover_macos_apps_in(&roots)
    }

    #[cfg(target_os = "windows")]
    {
        let mut roots = Vec::new();
        for key in ["LOCALAPPDATA", "PROGRAMFILES"] {
            if let Ok(val) = env::var(key) {
                let p = if key == "LOCALAPPDATA" {
                    PathBuf::from(val).join("Programs")
                } else {
                    PathBuf::from(val)
                };
                roots.push(p);
            }
        }
        discover_windows_apps_in(&roots)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn discover_macos_apps_in(roots: &[PathBuf]) -> Vec<DiscoveredApp> {
    #[derive(Deserialize)]
    struct AppInfoPlist {
        #[serde(rename = "CFBundleIdentifier")]
        bundle_id: Option<String>,
        #[serde(rename = "CFBundleDisplayName")]
        display_name: Option<String>,
        #[serde(rename = "CFBundleName")]
        bundle_name: Option<String>,
    }

    let mut apps = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("app") || !path.is_dir() {
                continue;
            }
            let path_str = path.to_string_lossy().to_string();
            if !seen_paths.insert(path_str.clone()) {
                continue;
            }

            let plist_path = path.join("Contents").join("Info.plist");
            let fallback_name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Unknown App".to_string());

            let parsed = plist::from_file::<_, AppInfoPlist>(&plist_path).ok();
            let name = parsed
                .as_ref()
                .and_then(|p| p.display_name.clone().or_else(|| p.bundle_name.clone()))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(fallback_name);
            let bundle_id = parsed.and_then(|p| p.bundle_id);

            apps.push(DiscoveredApp {
                name,
                path: path_str,
                app_kind: AppTargetKind::MacosApp,
                bundle_id,
            });
        }
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

#[cfg(target_os = "windows")]
pub(crate) fn discover_windows_apps_in(roots: &[PathBuf]) -> Vec<DiscoveredApp> {
    let mut apps = Vec::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                apps.push(DiscoveredApp {
                    name,
                    path: path.to_string_lossy().to_string(),
                    app_kind: AppTargetKind::WindowsExe,
                    bundle_id: None,
                });
            } else if path.is_dir() {
                if let Ok(sub_entries) = fs::read_dir(&path) {
                    for sub in sub_entries.flatten() {
                        let sub_path = sub.path();
                        if sub_path.is_file()
                            && sub_path
                                .extension()
                                .and_then(|e| e.to_str())
                                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                        {
                            let name = sub_path
                                .file_stem()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            apps.push(DiscoveredApp {
                                name,
                                path: sub_path.to_string_lossy().to_string(),
                                app_kind: AppTargetKind::WindowsExe,
                                bundle_id: None,
                            });
                        }
                    }
                }
            }
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn list_non_sensitive_subdir_hints(config_dir: &Path) -> Vec<String> {
    let mut hints = Vec::new();
    for sub in ["profiles", "instances", "workspaces"] {
        let candidate = config_dir.join(sub);
        if !candidate.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(candidate) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        if !name.starts_with('.') {
                            hints.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    hints.sort();
    hints.dedup();
    hints.truncate(24);
    hints
}

pub fn detect_linked_tools() -> Vec<LinkedToolStatus> {
    // Windows 版本按产品规划暂不包含 CC Switch / Cockpit Tools 等切号联动功能。
    #[cfg(target_os = "windows")]
    {
        Vec::new()
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut app_candidates_cc = Vec::new();
        let mut app_candidates_cockpit = Vec::new();
        let mut cfg_candidates_cc = Vec::new();
        let mut cfg_candidates_cockpit = Vec::new();

        #[cfg(target_os = "macos")]
        {
            app_candidates_cc.extend([
                PathBuf::from("/Applications/CC Switch.app"),
                PathBuf::from("/Applications/cc-switch.app"),
            ]);
            app_candidates_cockpit.extend([
                PathBuf::from("/Applications/Cockpit Tools.app"),
                PathBuf::from("/Applications/cockpit-tools.app"),
            ]);
            if let Ok(home) = env::var("HOME") {
                let h = PathBuf::from(home);
                app_candidates_cc.push(h.join("Applications/CC Switch.app"));
                app_candidates_cockpit.push(h.join("Applications/Cockpit Tools.app"));
                cfg_candidates_cc.push(h.join(".cc-switch"));
                cfg_candidates_cockpit.push(h.join(".cockpit-tools"));
            }
        }

        if let Some(cfg) = dirs::config_dir() {
            cfg_candidates_cc.push(cfg.join("cc-switch"));
            cfg_candidates_cockpit.push(cfg.join("cockpit-tools"));
        }
        if let Some(data) = dirs::data_local_dir() {
            cfg_candidates_cc.push(data.join("cc-switch"));
            cfg_candidates_cc.push(data.join("CC Switch"));
            cfg_candidates_cockpit.push(data.join("cockpit-tools"));
            cfg_candidates_cockpit.push(data.join("Cockpit Tools"));
        }

        vec![
            detect_single_tool(
                LinkedAccountTool::CcSwitch,
                "CC Switch",
                &app_candidates_cc,
                &cfg_candidates_cc,
            ),
            detect_single_tool(
                LinkedAccountTool::CockpitTools,
                "Cockpit Tools",
                &app_candidates_cockpit,
                &cfg_candidates_cockpit,
            ),
        ]
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub(crate) fn detect_single_tool(
    tool: LinkedAccountTool,
    name: &str,
    app_candidates: &[PathBuf],
    config_candidates: &[PathBuf],
) -> LinkedToolStatus {
    let app_path = app_candidates
        .iter()
        .find(|p| p.exists())
        .map(|p| p.to_string_lossy().to_string());
    let config_dir_path = config_candidates.iter().find(|p| p.is_dir());
    let profile_hints = config_dir_path
        .map(|dir| list_non_sensitive_subdir_hints(dir))
        .unwrap_or_default();
    let config_dir = config_dir_path.map(|p| p.to_string_lossy().to_string());

    LinkedToolStatus {
        tool,
        name: name.to_string(),
        installed: app_path.is_some() || config_dir.is_some(),
        app_path,
        config_dir,
        profile_hints,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn detects_linked_tool_directories_without_reading_secret_files() {
        let tmp = tempdir().unwrap();
        let cfg_dir = tmp.path().join("cockpit-tools");
        fs::create_dir_all(cfg_dir.join("instances/work-us")).unwrap();
        fs::create_dir_all(cfg_dir.join("profiles/design-team")).unwrap();
        // 放置一个包含敏感字段的文件，验证仅返回目录名且绝不读取文件内容
        fs::write(
            cfg_dir.join("tokens.json"),
            r#"{"secret":"sk-do-not-read"}"#,
        )
        .unwrap();

        let status = detect_single_tool(
            LinkedAccountTool::CockpitTools,
            "Cockpit Tools",
            &[],
            &[cfg_dir],
        );
        assert!(status.installed);
        assert_eq!(status.profile_hints, vec!["design-team", "work-us"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn discovers_macos_app_bundles_using_plist() {
        let tmp = tempdir().unwrap();
        let app = tmp.path().join("Sample Studio.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        let plist_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleDisplayName</key><string>Sample Studio</string>
  <key>CFBundleIdentifier</key><string>io.example.sample</string>
</dict></plist>"#;
        fs::write(app.join("Contents/Info.plist"), plist_xml).unwrap();

        let found = discover_macos_apps_in(&[tmp.path().to_path_buf()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Sample Studio");
        assert_eq!(found[0].bundle_id.as_deref(), Some("io.example.sample"));
    }
}
