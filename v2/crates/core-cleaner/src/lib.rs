use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use thiserror::Error;
use walkdir::WalkDir;

const MAX_SCAN_DEPTH: usize = 5;
const MAX_ITEMS_PER_TARGET: usize = 6000;
const MAX_LARGE_FILES: usize = 40;

#[derive(Debug, Error)]
pub enum CleanerError {
    #[error("无法确定用户主目录")]
    MissingHomeDir,
    #[error("路径不在允许的安全清理范围内：{0}")]
    UnsafePath(String),
    #[error("文件操作失败：{0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanerGroup {
    Creative,
    System,
    Developer,
    Trash,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupCategoryScan {
    pub id: String,
    pub group: CleanerGroup,
    pub title: String,
    pub description: String,
    pub default_selected: bool,
    pub trash_safe: bool,
    pub paths: Vec<String>,
    pub total_bytes: u64,
    pub item_count: usize,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFileEntry {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_at: Option<i64>,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageCleanupScan {
    pub scanned_at: String,
    pub total_reclaimable_bytes: u64,
    pub creative_bytes: u64,
    pub system_bytes: u64,
    pub developer_bytes: u64,
    pub trash_bytes: u64,
    pub categories: Vec<CleanupCategoryScan>,
    pub large_files: Vec<LargeFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupExecutionReport {
    pub dry_run: bool,
    pub moved_to_trash_count: usize,
    pub freed_bytes: u64,
    pub skipped_paths: Vec<String>,
    pub completed_at: String,
}

struct CategoryRule {
    id: &'static str,
    group: CleanerGroup,
    title: &'static str,
    description: &'static str,
    default_selected: bool,
    trash_safe: bool,
    rel_paths: &'static [&'static str],
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
const MACOS_CLEANER_RULES: &[CategoryRule] = &[
    CategoryRule {
        id: "adobe-media-cache",
        group: CleanerGroup::Creative,
        title: "Adobe 媒体与波形缓存",
        description: "Premiere / After Effects / Media Encoder 媒体索引与 Peak 缓存",
        default_selected: true,
        trash_safe: true,
        rel_paths: &[
            "Library/Application Support/Adobe/Common/Media Cache",
            "Library/Application Support/Adobe/Common/Media Cache Files",
            "Library/Application Support/Adobe/Common/Peak Files",
        ],
    },
    CategoryRule {
        id: "adobe-app-caches",
        group: CleanerGroup::Creative,
        title: "Adobe 应用运行缓存",
        description: "Illustrator / Photoshop 等创意应用临时缓存（不影响工程文件）",
        default_selected: true,
        trash_safe: true,
        rel_paths: &[
            "Library/Caches/Adobe",
            "Library/Caches/com.adobe.illustrator",
            "Library/Caches/com.adobe.Photoshop",
        ],
    },
    CategoryRule {
        id: "design-apps-cache",
        group: CleanerGroup::Creative,
        title: "Figma / Sketch / 剪映缓存",
        description: "桌面端界面与素材临时缓存，清理后下次启动自动重建",
        default_selected: true,
        trash_safe: true,
        rel_paths: &[
            "Library/Application Support/Figma/Cache",
            "Library/Application Support/Figma/Code Cache",
            "Library/Caches/com.bohemiancoding.sketch3",
            "Library/Caches/com.lemon.lvpro",
        ],
    },
    CategoryRule {
        id: "user-logs",
        group: CleanerGroup::System,
        title: "应用运行与崩溃日志",
        description: "历史诊断日志（~/Library/Logs），清理可安全释放空间",
        default_selected: true,
        trash_safe: true,
        rel_paths: &["Library/Logs"],
    },
    CategoryRule {
        id: "dev-caches",
        group: CleanerGroup::Developer,
        title: "开发构建与包管理器缓存",
        description: "Xcode DerivedData 与 Homebrew 下载缓存（按需勾选）",
        default_selected: false,
        trash_safe: true,
        rel_paths: &[
            "Library/Developer/Xcode/DerivedData",
            "Library/Caches/Homebrew",
        ],
    },
    CategoryRule {
        id: "user-trash",
        group: CleanerGroup::Trash,
        title: "系统废纸篓概览",
        description: "仅统计当前废纸篓占用；如需彻底清空请在 Finder 废纸篓中操作",
        default_selected: false,
        trash_safe: false,
        rel_paths: &[".Trash"],
    },
];

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const WINDOWS_CLEANER_RULES: &[CategoryRule] = &[
    CategoryRule {
        id: "adobe-media-cache",
        group: CleanerGroup::Creative,
        title: "Adobe 媒体与波形缓存",
        description: "Premiere / After Effects / Media Encoder 媒体索引与 Peak 缓存",
        default_selected: true,
        trash_safe: true,
        rel_paths: &[
            "AppData/Roaming/Adobe/Common/Media Cache",
            "AppData/Roaming/Adobe/Common/Media Cache Files",
            "AppData/Roaming/Adobe/Common/Peak Files",
        ],
    },
    CategoryRule {
        id: "adobe-app-caches",
        group: CleanerGroup::Creative,
        title: "Adobe 应用运行缓存",
        description: "Illustrator / Photoshop 等创意软件本地缓存（不影响工程文件）",
        default_selected: true,
        trash_safe: true,
        rel_paths: &[
            "AppData/Local/Adobe/Common/Media Cache Files",
            "AppData/Local/Adobe/Bridge",
        ],
    },
    CategoryRule {
        id: "design-apps-cache",
        group: CleanerGroup::Creative,
        title: "Figma / 剪映桌面缓存",
        description: "桌面端界面与素材临时缓存，移入回收站后下次启动自动重建",
        default_selected: true,
        trash_safe: true,
        rel_paths: &[
            "AppData/Roaming/Figma/Cache",
            "AppData/Roaming/Figma/Code Cache",
            "AppData/Local/JianyingPro/User Data/Cache",
        ],
    },
    CategoryRule {
        id: "user-temp",
        group: CleanerGroup::System,
        title: "用户临时文件目录",
        description: "Windows 用户级临时缓存（AppData\\Local\\Temp），移入回收站可还原",
        default_selected: false,
        trash_safe: true,
        rel_paths: &["AppData/Local/Temp"],
    },
    CategoryRule {
        id: "dev-caches",
        group: CleanerGroup::Developer,
        title: "开发与包管理器缓存",
        description: "npm / pnpm 下载缓存（按需勾选）",
        default_selected: false,
        trash_safe: true,
        rel_paths: &["AppData/Local/npm-cache", "AppData/Local/pnpm/store"],
    },
];

fn active_cleaner_rules() -> &'static [CategoryRule] {
    #[cfg(target_os = "windows")]
    {
        WINDOWS_CLEANER_RULES
    }
    #[cfg(not(target_os = "windows"))]
    {
        MACOS_CLEANER_RULES
    }
}

fn measure_directory_safe(root: &Path) -> (u64, usize) {
    if !root.exists() {
        return (0, 0);
    }
    if let Ok(meta) = fs::symlink_metadata(root) {
        if meta.file_type().is_symlink() {
            return (0, 0);
        }
        if meta.is_file() {
            return (meta.len(), 1);
        }
    }
    let mut total = 0u64;
    let mut count = 0usize;
    for entry in WalkDir::new(root)
        .max_depth(MAX_SCAN_DEPTH)
        .follow_links(false)
        .into_iter()
        .take(MAX_ITEMS_PER_TARGET + 1)
        .flatten()
    {
        if entry.path() == root {
            continue;
        }
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
                count += 1;
            }
        }
    }
    (total, count)
}

fn classify_large_file(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "dmg" | "pkg" | "iso" => "安装包镜像",
        "zip" | "tar" | "gz" | "rar" | "7z" => "压缩归档",
        "mp4" | "mov" | "mkv" | "prores" => "视频素材",
        "psd" | "psb" | "ai" | "aep" | "c4d" | "blend" => "大型设计工程",
        _ => "大文件",
    }
}

pub fn scan_large_files_in_roots(roots: &[PathBuf], min_size_mb: u64) -> Vec<LargeFileEntry> {
    let min_bytes = min_size_mb.max(10).saturating_mul(1024 * 1024);
    let mut found = Vec::new();
    for root in roots {
        if !fs::symlink_metadata(root).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        for entry in WalkDir::new(root)
            .max_depth(3)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() < min_bytes {
                continue;
            }
            let modified_at = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);
            let path = entry.path();
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            found.push(LargeFileEntry {
                path: path.display().to_string(),
                file_name,
                size_bytes: meta.len(),
                modified_at,
                kind: classify_large_file(path).to_string(),
            });
        }
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    found.truncate(MAX_LARGE_FILES);
    found
}

pub fn scan_storage_for_home(home: &Path, large_file_min_mb: u64) -> StorageCleanupScan {
    scan_storage_for_home_with_rules(home, large_file_min_mb, active_cleaner_rules())
}

fn scan_storage_for_home_with_rules(
    home: &Path,
    large_file_min_mb: u64,
    rules: &[CategoryRule],
) -> StorageCleanupScan {
    let mut categories = Vec::with_capacity(rules.len());
    let mut creative_bytes = 0u64;
    let mut system_bytes = 0u64;
    let mut developer_bytes = 0u64;
    let mut trash_bytes = 0u64;

    for rule in rules {
        let mut total_bytes = 0u64;
        let mut item_count = 0usize;
        let mut existing_paths = Vec::new();
        for rel in rule.rel_paths {
            let full = home.join(rel);
            if checked_home_child(home, &full).is_some() {
                let (bytes, items) = measure_directory_safe(&full);
                total_bytes = total_bytes.saturating_add(bytes);
                item_count = item_count.saturating_add(items);
                existing_paths.push(full.display().to_string());
            }
        }

        match rule.group {
            CleanerGroup::Creative => creative_bytes = creative_bytes.saturating_add(total_bytes),
            CleanerGroup::System => system_bytes = system_bytes.saturating_add(total_bytes),
            CleanerGroup::Developer => {
                developer_bytes = developer_bytes.saturating_add(total_bytes)
            }
            CleanerGroup::Trash => trash_bytes = trash_bytes.saturating_add(total_bytes),
        }

        categories.push(CleanupCategoryScan {
            id: rule.id.to_string(),
            group: rule.group,
            title: rule.title.to_string(),
            description: rule.description.to_string(),
            default_selected: rule.default_selected,
            trash_safe: rule.trash_safe,
            paths: existing_paths,
            total_bytes,
            item_count,
            available: total_bytes > 0,
        });
    }

    let large_roots: Vec<_> = ["Downloads", "Desktop"]
        .iter()
        .map(|dir| home.join(dir))
        .filter(|p| checked_home_child(home, p).is_some())
        .collect();
    let large_files = scan_large_files_in_roots(&large_roots, large_file_min_mb);
    let total_reclaimable_bytes = creative_bytes
        .saturating_add(system_bytes)
        .saturating_add(developer_bytes);

    StorageCleanupScan {
        scanned_at: chrono::Utc::now().to_rfc3339(),
        total_reclaimable_bytes,
        creative_bytes,
        system_bytes,
        developer_bytes,
        trash_bytes,
        categories,
        large_files,
    }
}

pub fn scan_storage(large_file_min_mb: u64) -> Result<StorageCleanupScan, CleanerError> {
    let home = dirs::home_dir().ok_or(CleanerError::MissingHomeDir)?;
    Ok(scan_storage_for_home(&home, large_file_min_mb))
}

/// Resolve a child without following any link below a trusted home directory.
pub fn checked_home_child(home: &Path, child: &Path) -> Option<PathBuf> {
    let rel = child.strip_prefix(home).ok()?;
    if rel.as_os_str().is_empty() {
        return None;
    }
    let mut path = home.canonicalize().ok()?;
    for component in rel.components() {
        let std::path::Component::Normal(part) = component else {
            return None;
        };
        path.push(part);
        if fs::symlink_metadata(&path).ok()?.file_type().is_symlink() {
            return None;
        }
    }
    Some(path)
}

#[cfg(target_os = "macos")]
fn trash_with_receipt(path: &Path) -> std::io::Result<Option<PathBuf>> {
    use objc2_foundation::{NSFileManager, NSURL};
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(std::io::Error::other("不接受符号链接"));
    }
    let url = NSURL::from_path(path, meta.is_dir(), None)
        .ok_or_else(|| std::io::Error::other("无效的文件路径"))?;
    let mut receipt = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut receipt))
        .map_err(|e| std::io::Error::other(e.localizedDescription().to_string()))?;
    Ok(receipt.and_then(|url| url.to_file_path()))
}

pub fn trash_item(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        trash_with_receipt(path).map(|_| ())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let meta = fs::symlink_metadata(path)?;
        if meta.file_type().is_symlink() {
            return Err(std::io::Error::other("不接受符号链接"));
        }
        let operation = if meta.is_dir() {
            "DeleteDirectory"
        } else {
            "DeleteFile"
        };
        // Keep the verbatim path for Rust's validation. The shell recycle operation
        // accepts the corresponding DOS or UNC path.
        let script = format!(
            r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName Microsoft.VisualBasic
$target = $env:CT_TRASH_TARGET
if ($target.StartsWith('\\?\UNC\', [StringComparison]::OrdinalIgnoreCase)) {{
  $target = '\\' + $target.Substring(8)
}} elseif ($target -match '^\\\\\?\\[A-Za-z]:\\') {{
  $target = $target.Substring(4)
}}
[Microsoft.VisualBasic.FileIO.FileSystem]::{operation}($target, 'OnlyErrorDialogs', 'SendToRecycleBin')
"#
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .env("CT_TRASH_TARGET", path)
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(std::io::Error::other(if err.is_empty() {
                "移入 Windows 回收站失败".to_string()
            } else {
                err
            }));
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "系统回收站当前支持 macOS 与 Windows",
        ))
    }
}

pub fn execute_cleanup_for_home(
    home: &Path,
    category_ids: &[String],
    large_file_paths: &[String],
    dry_run: bool,
) -> Result<CleanupExecutionReport, CleanerError> {
    execute_with(home, category_ids, large_file_paths, dry_run, trash_item)
}

#[cfg(test)]
fn simulate_cleanup_for_home(
    home: &Path,
    category_ids: &[String],
    large_file_paths: &[String],
    dry_run: bool,
) -> Result<CleanupExecutionReport, CleanerError> {
    execute_with(home, category_ids, large_file_paths, dry_run, |p| {
        let trash = home.join(".Trash");
        fs::create_dir_all(&trash)?;
        fs::rename(p, trash.join(p.file_name().unwrap()))
    })
}

fn execute_with(
    home: &Path,
    category_ids: &[String],
    large_file_paths: &[String],
    dry_run: bool,
    mut move_to_trash: impl FnMut(&Path) -> std::io::Result<()>,
) -> Result<CleanupExecutionReport, CleanerError> {
    let mut moved_to_trash_count = 0usize;
    let mut freed_bytes = 0u64;
    let mut skipped_paths = Vec::new();
    let mut candidates = std::collections::BTreeSet::new();
    // Validate every explicit selection before touching even the first category.
    for raw in large_file_paths {
        let p = Path::new(raw);
        let child = checked_home_child(home, p)
            .filter(|p| p.is_file())
            .filter(|_| {
                ["Downloads", "Desktop"]
                    .iter()
                    .any(|dir| p.starts_with(home.join(dir)))
            })
            .ok_or_else(|| CleanerError::UnsafePath(raw.clone()))?;
        candidates.insert(child);
    }

    for rule in active_cleaner_rules() {
        if !rule.trash_safe || !category_ids.iter().any(|id| id == rule.id) {
            continue;
        }
        for rel in rule.rel_paths {
            let root = home.join(rel);
            if !root.is_dir() {
                continue;
            }
            let Some(root) = checked_home_child(home, &root) else {
                skipped_paths.push(root.display().to_string());
                continue;
            };
            let Ok(entries) = fs::read_dir(&root) else {
                skipped_paths.push(root.display().to_string());
                continue;
            };
            for entry in entries {
                match entry {
                    Ok(e) if e.file_type().is_ok_and(|t| t.is_file() || t.is_dir()) => {
                        candidates.insert(e.path());
                    }
                    Ok(e) => skipped_paths.push(e.path().display().to_string()),
                    Err(_) => skipped_paths.push(root.display().to_string()),
                }
            }
        }
    }
    let trusted_home = home.canonicalize()?;
    for child in candidates {
        if checked_home_child(&trusted_home, &child).is_none() {
            skipped_paths.push(child.display().to_string());
            continue;
        }
        let bytes = measure_directory_safe(&child).0;
        if !dry_run && move_to_trash(&child).is_err() {
            skipped_paths.push(child.display().to_string());
            continue;
        }
        freed_bytes = freed_bytes.saturating_add(bytes);
        moved_to_trash_count += 1;
    }

    Ok(CleanupExecutionReport {
        dry_run,
        moved_to_trash_count,
        freed_bytes,
        skipped_paths,
        completed_at: chrono::Utc::now().to_rfc3339(),
    })
}

pub fn execute_cleanup(
    category_ids: &[String],
    large_file_paths: &[String],
    dry_run: bool,
) -> Result<CleanupExecutionReport, CleanerError> {
    let home = dirs::home_dir().ok_or(CleanerError::MissingHomeDir)?;
    execute_cleanup_for_home(&home, category_ids, large_file_paths, dry_run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires access to system Trash; uses only a new disposable test file"]
    fn native_trash_receipt_restores_own_fixture() {
        let dir = tempdir().unwrap();
        let file = tempfile::Builder::new()
            .prefix("ct-review-")
            .tempfile_in(dir.path())
            .unwrap();
        fs::write(file.path(), b"synthetic cleanup test").unwrap();
        let destination = trash_with_receipt(file.path())
            .unwrap()
            .expect("system trash destination");
        assert!(!file.path().exists());
        fs::rename(destination, file.path()).unwrap();
        assert_eq!(fs::read(file.path()).unwrap(), b"synthetic cleanup test");
    }

    #[test]
    fn validates_the_whole_selection_before_moving_and_deduplicates() {
        let dir = tempdir().unwrap();
        let home = dir.path();
        fs::create_dir(home.join("Downloads")).unwrap();
        let first = home.join("Downloads/sample");
        fs::write(&first, b"sample").unwrap();
        let path = first.display().to_string();
        let invalid = home.join("not-selected").display().to_string();
        assert!(simulate_cleanup_for_home(home, &[], &[path.clone(), invalid], false).is_err());
        assert!(first.exists());
        assert_eq!(
            simulate_cleanup_for_home(home, &[], &[path.clone(), path], true)
                .unwrap()
                .moved_to_trash_count,
            1
        );
        assert!(first.exists());
    }

    #[cfg(unix)]
    #[test]
    fn ignores_linked_scan_roots_and_refuses_linked_selections() {
        let dir = tempdir().unwrap();
        let other = tempdir().unwrap();
        fs::write(other.path().join("document"), b"unchanged").unwrap();
        std::os::unix::fs::symlink(other.path(), dir.path().join("Downloads")).unwrap();
        let path = dir.path().join("Downloads/document");
        assert!(checked_home_child(dir.path(), &path).is_none());
        assert!(
            simulate_cleanup_for_home(dir.path(), &[], &[path.display().to_string()], false)
                .is_err()
        );
        assert!(scan_storage_for_home(dir.path(), 10).large_files.is_empty());
    }

    #[test]
    fn scans_creative_caches_and_moves_safely_to_trash() {
        let dir = tempdir().unwrap();
        let home = dir.path();
        #[cfg(target_os = "windows")]
        let media_cache = home.join("AppData/Roaming/Adobe/Common/Media Cache Files");
        #[cfg(not(target_os = "windows"))]
        let media_cache = home.join("Library/Application Support/Adobe/Common/Media Cache Files");
        fs::create_dir_all(&media_cache).unwrap();
        fs::write(media_cache.join("clip-01.cfa"), vec![1u8; 4096]).unwrap();

        let downloads = home.join("Downloads");
        fs::create_dir_all(&downloads).unwrap();
        let big_dmg = downloads.join("installer.dmg");
        fs::write(&big_dmg, vec![2u8; 12 * 1024 * 1024]).unwrap();

        let scan = scan_storage_for_home(home, 10);
        assert_eq!(scan.creative_bytes, 4096);
        assert_eq!(scan.large_files.len(), 1);
        assert_eq!(scan.large_files[0].kind, "安装包镜像");

        // Dry run never removes anything
        let dry = simulate_cleanup_for_home(
            home,
            &["adobe-media-cache".to_string()],
            &[big_dmg.display().to_string()],
            true,
        )
        .unwrap();
        assert!(dry.dry_run);
        assert!(media_cache.join("clip-01.cfa").exists());
        assert!(big_dmg.exists());

        // Real run moves items into .Trash so they are recoverable
        let real = simulate_cleanup_for_home(
            home,
            &["adobe-media-cache".to_string()],
            &[big_dmg.display().to_string()],
            false,
        )
        .unwrap();
        assert_eq!(real.moved_to_trash_count, 2);
        assert!(!media_cache.join("clip-01.cfa").exists());
        assert!(!big_dmg.exists());
        assert!(home.join(".Trash/clip-01.cfa").exists());
        assert!(home.join(".Trash/installer.dmg").exists());
    }

    #[test]
    fn rejects_unsafe_paths_outside_downloads_and_desktop() {
        let dir = tempdir().unwrap();
        let home = dir.path();
        let doc = home.join("Documents/client-final.ai");
        fs::create_dir_all(doc.parent().unwrap()).unwrap();
        fs::write(&doc, b"precious artwork").unwrap();

        let err =
            simulate_cleanup_for_home(home, &[], &[doc.display().to_string()], false).unwrap_err();
        assert!(matches!(err, CleanerError::UnsafePath(_)));
        assert!(doc.exists());
    }

    #[test]
    fn scans_windows_cleaner_rules_accurately() {
        let dir = tempdir().unwrap();
        let home = dir.path();
        let adobe = home.join("AppData/Roaming/Adobe/Common/Media Cache Files");
        fs::create_dir_all(&adobe).unwrap();
        fs::write(adobe.join("clip.cfa"), vec![0u8; 4096]).unwrap();
        let figma = home.join("AppData/Roaming/Figma/Cache");
        fs::create_dir_all(&figma).unwrap();
        fs::write(figma.join("index.bin"), vec![1u8; 2048]).unwrap();

        let scan = scan_storage_for_home_with_rules(home, 100, WINDOWS_CLEANER_RULES);
        assert_eq!(scan.creative_bytes, 6144);
        assert!(scan
            .categories
            .iter()
            .any(|c| c.id == "adobe-media-cache" && c.total_bytes == 4096));
        assert!(scan
            .categories
            .iter()
            .any(|c| c.id == "design-apps-cache" && c.total_bytes == 2048));
    }
}
