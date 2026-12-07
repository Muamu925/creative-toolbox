use crate::ToolkitError;
use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CLIPBOARD_STATE_FILE: &str = "toolkit-clipboard.json";
const MAX_HISTORY_ITEMS: usize = 80;
const MAX_CLIP_CHARS: usize = 8192;

const TRACKING_QUERY_KEYS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "fbclid",
    "gclid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "igshid",
    "spm",
    "spm_id_from",
    "vd_source",
    "share_source",
    "share_medium",
    "share_plat",
    "share_session_id",
    "share_tag",
    "from_spmid",
    "buvid",
    "si",
    "ref",
    "ref_src",
    "feature",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: String,
    pub content: String,
    pub preview: String,
    pub kind: String, // "url" | "color" | "text"
    pub pinned: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextSnippet {
    pub id: String,
    pub trigger: String,
    pub title: String,
    pub body: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardToolkitState {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub history: Vec<ClipboardItem>,
    #[serde(default = "default_snippets")]
    pub snippets: Vec<TextSnippet>,
}

fn default_schema() -> u32 {
    1
}

fn default_snippets() -> Vec<TextSnippet> {
    let now = chrono::Utc::now().to_rfc3339();
    vec![
        TextSnippet {
            id: "snip-bleed".to_string(),
            trigger: ";bleed".to_string(),
            title: "常规印刷出血规范".to_string(),
            body: "成品四边统一预留 3 mm 出血，重要文字与标识距裁切线至少 5 mm；色彩模式 CMYK，位图有效分辨率 ≥ 300 ppi。".to_string(),
            updated_at: now.clone(),
        },
        TextSnippet {
            id: "snip-black".to_string(),
            trigger: ";k100".to_string(),
            title: "印刷纯黑与叠印提示".to_string(),
            body: "正文及细小线条请使用纯黑 C0 M0 Y0 K100 并勾选叠印填充；大面积黑底建议使用丰富黑 C30 M20 Y20 K100。".to_string(),
            updated_at: now.clone(),
        },
        TextSnippet {
            id: "snip-handoff".to_string(),
            trigger: ";deliver".to_string(),
            title: "印前交付核对清单".to_string(),
            body: "1. 字体已打包或安全转曲（保留未转曲原稿）\n2. 置入链接图已嵌入且色彩为 CMYK\n3. 刀版线设为专色并开启叠印描边\n4. 输出 PDF/X-4 含 3 mm 出血标记".to_string(),
            updated_at: now,
        },
    ]
}

impl Default for ClipboardToolkitState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            history: Vec::new(),
            snippets: default_snippets(),
        }
    }
}

pub fn load_clipboard_state(
    data_dir: &Path,
) -> Result<(ClipboardToolkitState, Option<PathBuf>), ToolkitError> {
    let path = data_dir.join(CLIPBOARD_STATE_FILE);
    let (mut state, backup) = load_or_recover::<ClipboardToolkitState>(&path)?;
    if state.snippets.is_empty() {
        state.snippets = default_snippets();
    }
    Ok((state, backup))
}

pub fn save_clipboard_state(
    data_dir: &Path,
    state: &ClipboardToolkitState,
) -> Result<(), ToolkitError> {
    save_state(&data_dir.join(CLIPBOARD_STATE_FILE), state)?;
    Ok(())
}

pub fn read_system_clipboard() -> Result<String, ToolkitError> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("pbpaste").output()?;
        if !out.status.success() {
            return Err(ToolkitError::CommandFailed(
                "读取系统剪贴板失败".to_string(),
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-Clipboard -Raw",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !out.status.success() {
            return Err(ToolkitError::CommandFailed(
                "读取 Windows 剪贴板失败".to_string(),
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err(ToolkitError::UnsupportedPlatform(
            "剪贴板读取当前支持 macOS 与 Windows".to_string(),
        ))
    }
}

pub fn write_system_clipboard(text: &str) -> Result<(), ToolkitError> {
    #[cfg(target_os = "macos")]
    {
        let mut child = Command::new("pbcopy").stdin(Stdio::piped()).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes())?;
        }
        let status = child.wait()?;
        if !status.success() {
            return Err(ToolkitError::CommandFailed(
                "写入系统剪贴板失败".to_string(),
            ));
        }
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut child = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; $raw = [Console]::In.ReadToEnd(); Set-Clipboard -Value $raw",
            ])
            .stdin(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes())?;
        }
        let status = child.wait()?;
        if !status.success() {
            return Err(ToolkitError::CommandFailed(
                "写入 Windows 剪贴板失败".to_string(),
            ));
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = text;
        Err(ToolkitError::UnsupportedPlatform(
            "剪贴板写入当前支持 macOS 与 Windows".to_string(),
        ))
    }
}

fn classify_clip(text: &str) -> &'static str {
    let trimmed = text.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return "url";
    }
    if trimmed.starts_with('#')
        && (trimmed.len() == 4 || trimmed.len() == 7)
        && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return "color";
    }
    "text"
}

fn hash_content_id(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("clip-{}", &digest[..12])
}

pub fn record_clipboard_text(state: &mut ClipboardToolkitState, raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let content: String = raw.chars().take(MAX_CLIP_CHARS).collect();
    let id = hash_content_id(&content);
    let was_pinned = state
        .history
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.pinned)
        .unwrap_or(false);
    state.history.retain(|i| i.id != id);

    let preview: String = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(140)
        .collect();

    state.history.insert(
        0,
        ClipboardItem {
            id,
            kind: classify_clip(&content).to_string(),
            content,
            preview,
            pinned: was_pinned,
            created_at: chrono::Utc::now().to_rfc3339(),
        },
    );

    // Keep pinned items first in eviction order; cap unpinned items cleanly
    let mut pinned = Vec::new();
    let mut unpinned = Vec::new();
    for item in state.history.drain(..) {
        if item.pinned {
            pinned.push(item);
        } else {
            unpinned.push(item);
        }
    }
    unpinned.truncate(MAX_HISTORY_ITEMS.saturating_sub(pinned.len()));
    pinned.extend(unpinned);
    state.history = pinned;
    true
}

/// Strips common marketing/tracking query parameters (`utm_*`, `fbclid`, `spm`, `vd_source`, etc.)
/// while preserving all functional query parameters and fragments.
pub fn clean_tracking_url(raw_url: &str) -> Result<(String, usize), ToolkitError> {
    let trimmed = raw_url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err(ToolkitError::InvalidInput(
            "请输入以 http:// 或 https:// 开头的链接".to_string(),
        ));
    }

    let (before_hash, hash_part) = match trimmed.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (trimmed, None),
    };
    let Some((base, query)) = before_hash.split_once('?') else {
        return Ok((trimmed.to_string(), 0));
    };

    let mut kept = Vec::new();
    let mut removed = 0usize;
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let key = pair.split_once('=').map(|(k, _)| k).unwrap_or(pair);
        let key_lower = key.to_ascii_lowercase();
        let is_tracker =
            key_lower.starts_with("utm_") || TRACKING_QUERY_KEYS.contains(&key_lower.as_str());
        if is_tracker {
            removed += 1;
        } else {
            kept.push(pair);
        }
    }

    let mut cleaned = base.to_string();
    if !kept.is_empty() {
        cleaned.push('?');
        cleaned.push_str(&kept.join("&"));
    }
    if let Some(frag) = hash_part {
        cleaned.push('#');
        cleaned.push_str(frag);
    }
    Ok((cleaned, removed))
}

pub fn upsert_snippet(
    state: &mut ClipboardToolkitState,
    id: Option<String>,
    trigger: String,
    title: String,
    body: String,
) -> Result<(), ToolkitError> {
    let trigger = trigger.trim().to_string();
    let title = title.trim().to_string();
    let body = body.trim().to_string();
    if title.is_empty() || body.is_empty() {
        return Err(ToolkitError::InvalidInput("标题与内容不能为空".to_string()));
    }
    let resolved_id = id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("snip-{}", chrono::Utc::now().timestamp_millis()));
    let now = chrono::Utc::now().to_rfc3339();
    state.snippets.retain(|s| s.id != resolved_id);
    state.snippets.insert(
        0,
        TextSnippet {
            id: resolved_id,
            trigger: if trigger.is_empty() {
                format!(";{}", title.chars().take(6).collect::<String>())
            } else {
                trigger
            },
            title,
            body,
            updated_at: now,
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_tracking_params_and_preserves_functional_query() {
        let (cleaned, removed) = clean_tracking_url(
            "https://www.bilibili.com/video/BV1xx?p=2&vd_source=abc123&utm_source=share&spm_id_from=333.999#t=42",
        )
        .unwrap();
        assert_eq!(removed, 3);
        assert_eq!(cleaned, "https://www.bilibili.com/video/BV1xx?p=2#t=42");
    }

    #[test]
    fn deduplicates_clipboard_and_keeps_pinned_items() {
        let mut st = ClipboardToolkitState::default();
        assert!(record_clipboard_text(&mut st, "#007AFF"));
        assert_eq!(st.history[0].kind, "color");
        st.history[0].pinned = true;
        assert!(record_clipboard_text(&mut st, "https://example.com"));
        assert!(record_clipboard_text(&mut st, "#007AFF"));
        assert_eq!(st.history.len(), 2);
        assert!(st.history[0].pinned);
    }
}
