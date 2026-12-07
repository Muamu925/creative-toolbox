use crate::catalog::{ExternalToolEntry, RuntimeSpec, RuntimesState};
use crate::RuntimeError;
use serde::{Deserialize, Serialize};
use std::env;
#[cfg(any(target_os = "macos", test))]
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectionSource {
    Builtin,
    Custom,
    Managed,
    SystemApp,
    Path,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedLocation {
    pub path: PathBuf,
    pub source: DetectionSource,
}

pub(crate) fn is_executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    if !path.is_absolute() || !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(windows)]
    {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    }
    #[cfg(not(any(unix, windows)))]
    {
        true
    }
}

fn launchable(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    if path.is_absolute() && path.is_dir() && path.extension().is_some_and(|e| e == "app") {
        return true;
    }
    is_executable(path)
}

pub fn find_in_path(binary_name: &str) -> Option<PathBuf> {
    if binary_name.trim().is_empty()
        || Path::new(binary_name)
            .file_name()
            .is_none_or(|n| n != binary_name)
    {
        return None;
    }
    #[allow(unused_mut)]
    let mut search_dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).collect())
        .unwrap_or_default();

    #[cfg(target_os = "macos")]
    {
        for extra in ["/opt/homebrew/bin", "/usr/local/bin"] {
            let p = PathBuf::from(extra);
            if !search_dirs.contains(&p) {
                search_dirs.push(p);
            }
        }
    }

    for dir in search_dirs.into_iter().filter(|p| p.is_absolute()) {
        let candidate = dir.join(binary_name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
        #[cfg(target_os = "windows")]
        {
            if !binary_name.to_ascii_lowercase().ends_with(".exe") {
                let exe = dir.join(format!("{binary_name}.exe"));
                if is_executable(&exe) {
                    return Some(exe);
                }
            }
        }
    }
    None
}

pub fn detect_external_tool(
    entry: &ExternalToolEntry,
    state: &RuntimesState,
) -> Option<DetectedLocation> {
    if let Some(custom) = state.custom_tool_paths.get(&entry.id) {
        let path = PathBuf::from(custom);
        if launchable(&path) {
            return Some(DetectedLocation {
                path,
                source: DetectionSource::Custom,
            });
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(app_path) = detect_macos_app(
            &entry.detect.macos.app_names,
            &entry.detect.macos.bundle_ids,
        ) {
            return Some(DetectedLocation {
                path: app_path,
                source: DetectionSource::SystemApp,
            });
        }
        for cli in &entry.detect.macos.cli_names {
            if let Some(path) = find_in_path(cli) {
                return Some(DetectedLocation {
                    path,
                    source: DetectionSource::Path,
                });
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        for known in &entry.detect.windows.known_paths {
            let expanded = expand_windows_env(known);
            let p = PathBuf::from(expanded);
            if is_executable(&p) {
                return Some(DetectedLocation {
                    path: p,
                    source: DetectionSource::SystemApp,
                });
            }
        }
        for exe in &entry.detect.windows.exe_names {
            if let Some(path) = find_in_path(exe) {
                return Some(DetectedLocation {
                    path,
                    source: DetectionSource::Path,
                });
            }
        }
        for cli in &entry.detect.windows.cli_names {
            if let Some(path) = find_in_path(cli) {
                return Some(DetectedLocation {
                    path,
                    source: DetectionSource::Path,
                });
            }
        }
    }

    None
}

#[cfg(target_os = "macos")]
fn detect_macos_app(app_names: &[String], bundle_ids: &[String]) -> Option<PathBuf> {
    let mut roots = vec![PathBuf::from("/Applications")];
    if let Ok(home) = env::var("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }

    detect_macos_app_in(&roots, app_names, bundle_ids)
}

#[cfg(target_os = "macos")]
fn detect_macos_app_in(
    roots: &[PathBuf],
    app_names: &[String],
    bundle_ids: &[String],
) -> Option<PathBuf> {
    for root in roots {
        for name in app_names {
            let candidate = root.join(name);
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }

    if !bundle_ids.is_empty() {
        for root in roots {
            if let Ok(entries) = fs::read_dir(root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("app") {
                        continue;
                    }
                    let plist = path.join("Contents").join("Info.plist");
                    #[derive(Deserialize)]
                    struct BundleInfo {
                        #[serde(rename = "CFBundleIdentifier")]
                        id: String,
                    }
                    if plist::from_file::<_, BundleInfo>(plist)
                        .is_ok_and(|info| bundle_ids.contains(&info.id))
                    {
                        return Some(path);
                    }
                }
            }
        }
    }

    None
}

#[cfg(target_os = "windows")]
fn expand_windows_env(raw: &str) -> String {
    let mut out = raw.to_string();
    for key in [
        "LOCALAPPDATA",
        "PROGRAMFILES",
        "PROGRAMFILES(X86)",
        "USERPROFILE",
    ] {
        if let Ok(val) = env::var(key) {
            out = out.replace(&format!("%{key}%"), &val);
        }
    }
    out
}

pub fn detect_runtime(
    spec: &RuntimeSpec,
    state: &RuntimesState,
    runtimes_dir: &Path,
) -> Option<DetectedLocation> {
    if spec.kind == "builtin" {
        return Some(DetectedLocation {
            path: PathBuf::from(&spec.binary_name),
            source: DetectionSource::Builtin,
        });
    }

    if let Some(custom) = state.custom_runtime_paths.get(&spec.id) {
        let p = PathBuf::from(custom);
        if is_executable(&p) {
            return Some(DetectedLocation {
                path: p,
                source: DetectionSource::Custom,
            });
        }
    }

    if let Some(managed) = state.installed_runtimes.get(&spec.id) {
        let p = PathBuf::from(managed);
        if is_executable(&p) {
            return Some(DetectedLocation {
                path: p,
                source: DetectionSource::Managed,
            });
        }
    }

    let managed_default = runtimes_dir.join(&spec.id).join(&spec.binary_name);
    if is_executable(&managed_default) {
        return Some(DetectedLocation {
            path: managed_default,
            source: DetectionSource::Managed,
        });
    }

    find_in_path(&spec.binary_name).map(|path| DetectedLocation {
        path,
        source: DetectionSource::Path,
    })
}

fn spawn_detached(mut command: Command) -> std::io::Result<()> {
    use std::process::Stdio;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn launch_external_tool(resolved_path: &Path) -> Result<(), RuntimeError> {
    if !launchable(resolved_path) {
        return Err(RuntimeError::PathNotFound(resolved_path.to_path_buf()));
    }

    #[cfg(target_os = "macos")]
    {
        if resolved_path.extension().and_then(|e| e.to_str()) == Some("app") {
            let mut command = Command::new("/usr/bin/open");
            command.arg("-a").arg(resolved_path);
            spawn_detached(command)?;
            return Ok(());
        }
    }

    spawn_detached(Command::new(resolved_path))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ExternalToolDetect;
    use tempfile::tempdir;

    #[test]
    fn custom_path_override_takes_priority() {
        let tmp = tempdir().unwrap();
        let fake_bin = tmp.path().join("my-tool.exe");
        fs::write(&fake_bin, "demo").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&fake_bin, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let entry = ExternalToolEntry {
            id: "demo-tool".to_string(),
            name: "Demo".to_string(),
            category: "测试".to_string(),
            summary: "summary".to_string(),
            license: "MIT".to_string(),
            homepage: "https://example.com".to_string(),
            releases_url: "https://example.com/releases".to_string(),
            tags: vec![],
            detect: ExternalToolDetect::default(),
        };

        let mut state = RuntimesState::default();
        assert!(detect_external_tool(&entry, &state).is_none());

        state.set_custom_tool_path("demo-tool", Some(fake_bin.to_string_lossy().to_string()));
        let detected = detect_external_tool(&entry, &state).unwrap();
        assert_eq!(detected.source, DetectionSource::Custom);
        assert_eq!(detected.path, fake_bin);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod plist_tests {
    use super::*;

    #[test]
    fn matches_only_exact_bundle_identifier_in_binary_and_xml_plists() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Renamed.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        let info = app.join("Contents/Info.plist");
        let contents = serde_json::json!({"CFBundleIdentifier":"com.test.tool","CFBundleName":"com.test.other"});
        let roots = [dir.path().to_owned()];
        for binary in [true, false] {
            if binary {
                plist::to_file_binary(&info, &contents).unwrap();
            } else {
                plist::to_file_xml(&info, &contents).unwrap();
            }
            assert_eq!(
                detect_macos_app_in(&roots, &[], &["com.test.tool".into()]),
                Some(app.clone())
            );
            assert!(detect_macos_app_in(
                &roots,
                &[],
                &["com.test.other".into(), "com.test".into()]
            )
            .is_none());
        }
    }
}
