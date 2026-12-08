use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use thiserror::Error;
use walkdir::WalkDir;

pub const ASSISTANT_CONFIG_FILE: &str = "assistant-config.json";
const MAX_DOC_BYTES: u64 = 256 * 1024;
const MAX_HISTORY_TURNS: usize = 12;

#[derive(Debug, Error)]
pub enum AssistantError {
    #[error("状态存储错误：{0}")]
    State(#[from] core_plugin::StateError),
    #[error("请先配置 API Key 后再发起在线对话")]
    MissingApiKey,
    #[error("无效的 API 接口地址：{0}")]
    InvalidEndpoint(String),
    #[error("无效的输入参数：{0}")]
    InvalidInput(String),
    #[error("网络请求失败：{0}")]
    Network(String),
    #[error("模型服务返回异常（HTTP {status}）：{message}")]
    Upstream { status: u16, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderPreset {
    #[default]
    Deepseek,
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantConfig {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub provider_preset: ProviderPreset,
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_true")]
    pub include_local_docs: bool,
    #[serde(default)]
    pub system_prompt_extra: String,
}

fn default_schema_version() -> u32 {
    1
}

fn default_base_url() -> String {
    "https://api.deepseek.com/v1".to_string()
}

fn default_model() -> String {
    "deepseek-chat".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for AssistantConfig {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            provider_preset: ProviderPreset::Deepseek,
            base_url: default_base_url(),
            model: default_model(),
            api_key: String::new(),
            include_local_docs: true,
            system_prompt_extra: String::new(),
        }
    }
}

/// Safe DTO exposed to the frontend: never returns the raw API key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantConfigView {
    pub provider_preset: ProviderPreset,
    pub base_url: String,
    pub model: String,
    pub has_api_key: bool,
    pub api_key_masked: Option<String>,
    pub include_local_docs: bool,
    pub system_prompt_extra: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssistantConfigUpdate {
    pub provider_preset: ProviderPreset,
    pub base_url: String,
    pub model: String,
    /// `None` keeps existing key; `Some("")` clears key; `Some("sk-...")` updates key.
    pub api_key: Option<String>,
    pub include_local_docs: bool,
    pub system_prompt_extra: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocSnippet {
    pub source: String,
    pub title: String,
    pub excerpt: String,
    pub score: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantReply {
    pub answer: String,
    pub model: String,
    pub referenced_docs: Vec<DocSnippet>,
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub answered_at: String,
}

pub fn mask_api_key(key: &str) -> Option<String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return Some("••••••••".to_string());
    }
    let prefix: String = chars[..3].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    Some(format!("{prefix}••••{suffix}"))
}

impl AssistantConfig {
    pub fn to_view(&self) -> AssistantConfigView {
        let trimmed = self.api_key.trim();
        AssistantConfigView {
            provider_preset: self.provider_preset,
            base_url: self.base_url.clone(),
            model: self.model.clone(),
            has_api_key: !trimmed.is_empty(),
            api_key_masked: mask_api_key(trimmed),
            include_local_docs: self.include_local_docs,
            system_prompt_extra: self.system_prompt_extra.clone(),
        }
    }
}

pub fn validate_base_url(raw: &str) -> Result<String, AssistantError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AssistantError::InvalidEndpoint(
            "接口地址不能为空".to_string(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    let is_https = lower.starts_with("https://");
    let is_loopback_http = lower.starts_with("http://127.0.0.1")
        || lower.starts_with("http://localhost")
        || lower.starts_with("http://[::1]");
    if !is_https && !is_loopback_http {
        return Err(AssistantError::InvalidEndpoint(
            "仅支持 HTTPS 接口或本机回环地址（127.0.0.1 / localhost）".to_string(),
        ));
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(AssistantError::InvalidEndpoint(
            "接口地址不可包含空白字符".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn load_config(data_dir: &Path) -> Result<(AssistantConfig, Option<PathBuf>), AssistantError> {
    let path = data_dir.join(ASSISTANT_CONFIG_FILE);
    Ok(load_or_recover(&path)?)
}

pub fn save_config(data_dir: &Path, config: &AssistantConfig) -> Result<(), AssistantError> {
    let path = data_dir.join(ASSISTANT_CONFIG_FILE);
    Ok(save_state(&path, config)?)
}

pub fn apply_config_update(
    config: &mut AssistantConfig,
    update: AssistantConfigUpdate,
) -> Result<(), AssistantError> {
    let base_url = validate_base_url(&update.base_url)?;
    let model = update.model.trim();
    if model.is_empty() || model.chars().count() > 120 {
        return Err(AssistantError::InvalidInput(
            "模型名称长度须在 1 至 120 个字符之间".to_string(),
        ));
    }
    config.provider_preset = update.provider_preset;
    config.base_url = base_url;
    config.model = model.to_string();
    config.include_local_docs = update.include_local_docs;
    config.system_prompt_extra = update
        .system_prompt_extra
        .trim()
        .chars()
        .take(2000)
        .collect();

    if let Some(key) = update.api_key {
        config.api_key = key.trim().to_string();
    }
    Ok(())
}

fn tokenize_query(query: &str) -> Vec<String> {
    let mut tokens = BTreeSet::new();
    let lower = query.to_ascii_lowercase();
    for word in
        lower.split(|c: char| !c.is_alphanumeric() && !('\u{4e00}'..='\u{9fff}').contains(&c))
    {
        let w = word.trim();
        if w.is_empty() {
            continue;
        }
        if w.chars().all(|c| c.is_ascii_alphanumeric()) {
            if w.len() >= 2 {
                tokens.insert(w.to_string());
            }
        } else {
            tokens.insert(w.to_string());
            // Generate CJK bigrams for natural Chinese keyword matching
            let chars: Vec<char> = w.chars().collect();
            for pair in chars.windows(2) {
                tokens.insert(pair.iter().collect());
            }
        }
    }
    tokens.into_iter().collect()
}

fn extract_markdown_chunks(source_label: &str, content: &str) -> Vec<(String, String, String)> {
    let mut chunks = Vec::new();
    let mut current_title = source_label.to_string();
    let mut current_body = String::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            if !current_body.trim().is_empty() {
                chunks.push((
                    source_label.to_string(),
                    current_title.clone(),
                    current_body.trim().to_string(),
                ));
                current_body.clear();
            }
            let heading = trimmed.trim_start_matches('#').trim();
            if !heading.is_empty() {
                current_title = heading.to_string();
            }
        } else {
            if !current_body.is_empty() {
                current_body.push('\n');
            }
            current_body.push_str(line);
        }
    }
    if !current_body.trim().is_empty() {
        chunks.push((
            source_label.to_string(),
            current_title,
            current_body.trim().to_string(),
        ));
    }
    chunks
}

fn collect_local_chunks(resource_roots: &[PathBuf]) -> Vec<(String, String, String)> {
    let mut chunks = Vec::new();
    let mut seen_files = BTreeSet::new();

    for root in resource_roots {
        let docs_dir = root.join("docs");
        if docs_dir.is_dir() {
            for entry in WalkDir::new(&docs_dir)
                .max_depth(3)
                .follow_links(false)
                .into_iter()
                .filter_map(Result::ok)
            {
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                if let Ok(meta) = fs::metadata(path) {
                    if meta.len() > MAX_DOC_BYTES {
                        continue;
                    }
                }
                let key = path.display().to_string();
                if !seen_files.insert(key) {
                    continue;
                }
                if let Ok(content) = fs::read_to_string(path) {
                    let label = path
                        .strip_prefix(&docs_dir)
                        .ok()
                        .map(|rel| rel.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_else(|| {
                            path.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("doc.md")
                                .to_string()
                        });
                    chunks.extend(extract_markdown_chunks(&label, &content));
                }
            }
        }

        // Also index built-in plugin manifests so the assistant knows every tool's inputs & parameters
        let plugins_dir = root.join("plugins");
        if plugins_dir.is_dir() {
            for entry in WalkDir::new(&plugins_dir)
                .max_depth(3)
                .follow_links(false)
                .into_iter()
                .filter_map(Result::ok)
            {
                if entry.file_name() != "ct-plugin.json" || !entry.file_type().is_file() {
                    continue;
                }
                if let Ok(raw) = fs::read_to_string(entry.path()) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let name = val["name"].as_str().unwrap_or("插件");
                        let id = val["id"].as_str().unwrap_or("plugin");
                        let desc = val["description"].as_str().unwrap_or("");
                        let exts = val["accept_extensions"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|v| v.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            })
                            .unwrap_or_default();
                        let summary = format!(
                            "插件 ID：{id}\n名称：{name}\n支持扩展名：{exts}\n说明：{desc}"
                        );
                        chunks.push((
                            format!("plugin:{id}"),
                            format!("内置插件 · {name}"),
                            summary,
                        ));
                    }
                }
            }
        }
    }

    chunks
}

pub fn search_local_docs(resource_roots: &[PathBuf], query: &str, limit: usize) -> Vec<DocSnippet> {
    let tokens = tokenize_query(query);
    if tokens.is_empty() || limit == 0 {
        return Vec::new();
    }

    let chunks = collect_local_chunks(resource_roots);
    let mut scored: Vec<DocSnippet> = chunks
        .into_iter()
        .filter_map(|(source, title, body)| {
            let title_lower = title.to_ascii_lowercase();
            let body_lower = body.to_ascii_lowercase();
            let mut score = 0u32;
            for tok in &tokens {
                if title_lower.contains(tok) {
                    score = score.saturating_add(4);
                }
                if body_lower.contains(tok) {
                    score = score.saturating_add(1);
                }
            }
            if score == 0 {
                return None;
            }
            let excerpt: String = body.chars().take(560).collect();
            Some(DocSnippet {
                source,
                title,
                excerpt,
                score,
            })
        })
        .collect();

    scored.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.source.cmp(&b.source)));
    scored.truncate(limit);
    scored
}

fn build_system_prompt(config: &AssistantConfig, docs: &[DocSnippet]) -> String {
    let mut prompt = String::from(
        "你是「创作工具箱」内置专业设计工作流与工具助手。请使用简明、准确、正式的中文回复。\n\
         你的职责：\n\
         1. 依据下方本机工具箱文档、平面设计网格系统知识库与插件清单，准确解答工具箱各功能（工作台、闲时自动保存与核验、字体管理与临时激活、Illustrator 转曲还原桥接、版面网格系统分割计算器、时区环境启动、插件运行、外部工具与引擎管理）的使用方法。\n\
         2. 结合权威设计理论（瑞士模块与基线网格、范德格拉夫经典装订比例、复合程序网格、W3C CLREQ 中文版心规范）解答平面设计、矢量排版、印前输出、字体版权与色彩管理等专业问题。\n\
         3. 不编造工具箱尚未实现的功能；若涉及人工确认项（如 Illustrator 插件安装或文档重开核验），须明确说明边界。\n",
    );

    if !config.system_prompt_extra.trim().is_empty() {
        prompt.push_str("\n用户补充要求：\n");
        prompt.push_str(config.system_prompt_extra.trim());
        prompt.push('\n');
    }

    if !docs.is_empty() {
        prompt.push_str("\n以下为从本机创作工具箱文档检索到的相关参考片段：\n");
        for (idx, doc) in docs.iter().enumerate() {
            prompt.push_str(&format!(
                "\n[参考 {}] {} — {}\n{}\n",
                idx + 1,
                doc.source,
                doc.title,
                doc.excerpt
            ));
        }
    }

    prompt
}

#[derive(Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamChunkPayload {
    pub request_id: String,
    pub content_delta: String,
    pub reasoning_delta: String,
    pub model: Option<String>,
}

#[derive(Deserialize)]
struct StreamChunkResponse {
    model: Option<String>,
    choices: Vec<StreamChunkChoice>,
}

#[derive(Deserialize)]
struct StreamChunkChoice {
    delta: StreamDelta,
}

#[derive(Deserialize)]
struct StreamDelta {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    reasoning_content: Option<String>,
}

/// Parses a single SSE `data: ...` line from an OpenAI/DeepSeek streaming response.
/// Returns `Ok(None)` for comments/keepalives, `Ok(Some(true))` for `[DONE]`,
/// or `Ok(Some(false))` after invoking `on_chunk` when a delta payload was extracted.
pub fn parse_sse_line<F>(
    trimmed: &str,
    resolved_model: &mut String,
    mut on_chunk: F,
) -> Option<bool>
where
    F: FnMut(&str, &str, Option<&str>),
{
    if trimmed.is_empty() || trimmed.starts_with(':') {
        return None;
    }
    let data = trimmed.strip_prefix("data:").map(str::trim)?;
    if data == "[DONE]" {
        return Some(true);
    }
    if let Ok(parsed) = serde_json::from_str::<StreamChunkResponse>(data) {
        if let Some(m) = parsed.model.as_deref() {
            if !m.is_empty() {
                *resolved_model = m.to_string();
            }
        }
        if let Some(choice) = parsed.choices.into_iter().next() {
            let c_delta = choice.delta.content.unwrap_or_default();
            let r_delta = choice.delta.reasoning_content.unwrap_or_default();
            if !c_delta.is_empty() || !r_delta.is_empty() {
                on_chunk(&c_delta, &r_delta, Some(resolved_model.as_str()));
            }
        }
    }
    Some(false)
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    model: Option<String>,
    choices: Vec<ChatCompletionChoice>,
    usage: Option<ChatCompletionUsage>,
}

#[derive(Deserialize)]
struct ChatCompletionChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatCompletionUsage {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
}

pub fn ask_assistant(
    config: &AssistantConfig,
    resource_roots: &[PathBuf],
    user_message: &str,
    history: &[ChatMessage],
) -> Result<AssistantReply, AssistantError> {
    let question = user_message.trim();
    if question.is_empty() {
        return Err(AssistantError::InvalidInput("请输入问题内容".to_string()));
    }
    let api_key = config.api_key.trim();
    if api_key.is_empty() {
        return Err(AssistantError::MissingApiKey);
    }
    let base_url = validate_base_url(&config.base_url)?;
    let referenced_docs = if config.include_local_docs {
        search_local_docs(resource_roots, question, 4)
    } else {
        Vec::new()
    };

    let mut messages = Vec::with_capacity(MAX_HISTORY_TURNS + 2);
    messages.push(ChatMessage {
        role: "system".to_string(),
        content: build_system_prompt(config, &referenced_docs),
    });

    let skip = history.len().saturating_sub(MAX_HISTORY_TURNS);
    for msg in history.iter().skip(skip) {
        if matches!(msg.role.as_str(), "user" | "assistant") && !msg.content.trim().is_empty() {
            messages.push(ChatMessage {
                role: msg.role.clone(),
                content: msg.content.trim().to_string(),
            });
        }
    }
    messages.push(ChatMessage {
        role: "user".to_string(),
        content: question.to_string(),
    });

    let endpoint = format!("{base_url}/chat/completions");
    let body = serde_json::to_string(&ChatCompletionRequest {
        model: config.model.clone(),
        messages,
        temperature: 0.3,
        stream: None,
    })
    .map_err(|e| AssistantError::InvalidInput(e.to_string()))?;

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| AssistantError::Network(e.to_string()))?;

    let resp = client
        .post(&endpoint)
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {api_key}"))
        .body(body)
        .send()
        .map_err(|e| AssistantError::Network(e.to_string()))?;

    let status = resp.status();
    let raw_text = resp
        .text()
        .map_err(|e| AssistantError::Network(e.to_string()))?;

    if !status.is_success() {
        let brief: String = raw_text.chars().take(240).collect();
        return Err(AssistantError::Upstream {
            status: status.as_u16(),
            message: brief,
        });
    }

    let parsed: ChatCompletionResponse = serde_json::from_str(&raw_text)
        .map_err(|e| AssistantError::Network(format!("无法解析模型响应：{e}")))?;

    let answer = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .unwrap_or_default();

    Ok(AssistantReply {
        answer,
        model: parsed.model.unwrap_or_else(|| config.model.clone()),
        referenced_docs,
        prompt_tokens: parsed.usage.as_ref().and_then(|u| u.prompt_tokens),
        completion_tokens: parsed.usage.as_ref().and_then(|u| u.completion_tokens),
        answered_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// Real SSE streaming chat completion against DeepSeek / OpenAI-compatible APIs.
/// Invokes `on_chunk(content_delta, reasoning_delta, model_opt)` as each SSE event arrives,
/// and supports cooperative cancellation via `cancel_flag`.
pub fn ask_assistant_stream<F>(
    config: &AssistantConfig,
    resource_roots: &[PathBuf],
    user_message: &str,
    history: &[ChatMessage],
    page_context: Option<&str>,
    cancel_flag: &AtomicBool,
    mut on_chunk: F,
) -> Result<AssistantReply, AssistantError>
where
    F: FnMut(&str, &str, Option<&str>),
{
    let question = user_message.trim();
    if question.is_empty() {
        return Err(AssistantError::InvalidInput("请输入问题内容".to_string()));
    }
    let api_key = config.api_key.trim();
    if api_key.is_empty() {
        return Err(AssistantError::MissingApiKey);
    }
    let base_url = validate_base_url(&config.base_url)?;
    let search_query = match page_context {
        Some(ctx) if !ctx.trim().is_empty() => format!("{question} {}", ctx.trim()),
        _ => question.to_string(),
    };
    let referenced_docs = if config.include_local_docs {
        search_local_docs(resource_roots, &search_query, 4)
    } else {
        Vec::new()
    };

    let mut sys_prompt = build_system_prompt(config, &referenced_docs);
    if let Some(ctx) = page_context {
        if !ctx.trim().is_empty() {
            sys_prompt.push_str("\n用户当前所在功能页面上下文：");
            sys_prompt.push_str(ctx.trim());
            sys_prompt.push('\n');
        }
    }

    let mut messages = Vec::with_capacity(MAX_HISTORY_TURNS + 2);
    messages.push(ChatMessage {
        role: "system".to_string(),
        content: sys_prompt,
    });

    let skip = history.len().saturating_sub(MAX_HISTORY_TURNS);
    for msg in history.iter().skip(skip) {
        if matches!(msg.role.as_str(), "user" | "assistant") && !msg.content.trim().is_empty() {
            messages.push(ChatMessage {
                role: msg.role.clone(),
                content: msg.content.trim().to_string(),
            });
        }
    }
    messages.push(ChatMessage {
        role: "user".to_string(),
        content: question.to_string(),
    });

    let endpoint = format!("{base_url}/chat/completions");
    let body = serde_json::to_string(&ChatCompletionRequest {
        model: config.model.clone(),
        messages,
        temperature: 0.3,
        stream: Some(true),
    })
    .map_err(|e| AssistantError::InvalidInput(e.to_string()))?;

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| AssistantError::Network(e.to_string()))?;

    let resp = client
        .post(&endpoint)
        .header("Content-Type", "application/json")
        .header("Accept", "text/event-stream")
        .header("Authorization", format!("Bearer {api_key}"))
        .body(body)
        .send()
        .map_err(|e| AssistantError::Network(e.to_string()))?;

    let status = resp.status();
    if !status.is_success() {
        let raw_text = resp.text().unwrap_or_default();
        let brief: String = raw_text.chars().take(240).collect();
        return Err(AssistantError::Upstream {
            status: status.as_u16(),
            message: brief,
        });
    }

    let mut reader = BufReader::new(resp);
    let mut line = String::new();
    let mut full_answer = String::new();
    let mut resolved_model = config.model.clone();

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        line.clear();
        let read_bytes = reader
            .read_line(&mut line)
            .map_err(|e| AssistantError::Network(format!("流式读取中断：{e}")))?;
        if read_bytes == 0 {
            break;
        }
        let trimmed = line.trim();
        let mut chunk_done = false;
        if let Some(is_done) = parse_sse_line(trimmed, &mut resolved_model, |c, r, m| {
            full_answer.push_str(c);
            on_chunk(c, r, m);
        }) {
            chunk_done = is_done;
        }
        if chunk_done {
            break;
        }
    }

    Ok(AssistantReply {
        answer: full_answer,
        model: resolved_model,
        referenced_docs,
        prompt_tokens: None,
        completion_tokens: None,
        answered_at: chrono::Utc::now().to_rfc3339(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn masks_api_key_and_validates_endpoints() {
        assert_eq!(
            mask_api_key("sk-1234567890abcdef").as_deref(),
            Some("sk-••••cdef")
        );
        assert_eq!(mask_api_key("short").as_deref(), Some("••••••••"));
        assert_eq!(mask_api_key("   "), None);

        assert!(validate_base_url("https://api.deepseek.com/v1/").is_ok());
        assert!(validate_base_url("http://127.0.0.1:11434/v1").is_ok());
        assert!(validate_base_url("http://example.com/v1").is_err());
    }

    #[test]
    fn searches_local_docs_and_persists_config_without_exposing_raw_key() {
        let dir = tempdir().unwrap();
        let data_dir = dir.path().join("data");
        let res_dir = dir.path().join("res");
        fs::create_dir_all(res_dir.join("docs")).unwrap();
        fs::write(
            res_dir.join("docs/ILLUSTRATOR_TEXT_RECOVERY_DESIGN.md"),
            "# Illustrator 转曲恢复插件\n支持多轮廓汉字聚类与本机字体临时激活桥接。\n",
        )
        .unwrap();

        let (mut cfg, backup) = load_config(&data_dir).unwrap();
        assert!(backup.is_none());
        apply_config_update(
            &mut cfg,
            AssistantConfigUpdate {
                provider_preset: ProviderPreset::Deepseek,
                base_url: "https://api.deepseek.com/v1".to_string(),
                model: "deepseek-chat".to_string(),
                api_key: Some("sk-secret-key-9876".to_string()),
                include_local_docs: true,
                system_prompt_extra: String::new(),
            },
        )
        .unwrap();
        save_config(&data_dir, &cfg).unwrap();

        let (reloaded, _) = load_config(&data_dir).unwrap();
        let view = reloaded.to_view();
        assert!(view.has_api_key);
        assert_eq!(view.api_key_masked.as_deref(), Some("sk-••••9876"));

        // Keeping api_key: None preserves existing secret
        let mut updated = reloaded.clone();
        apply_config_update(
            &mut updated,
            AssistantConfigUpdate {
                provider_preset: ProviderPreset::Deepseek,
                base_url: "https://api.deepseek.com/v1".to_string(),
                model: "deepseek-reasoner".to_string(),
                api_key: None,
                include_local_docs: true,
                system_prompt_extra: "偏重印前检查".to_string(),
            },
        )
        .unwrap();
        assert_eq!(updated.api_key, "sk-secret-key-9876");

        let hits = search_local_docs(&[res_dir], "转曲 汉字 字体", 3);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].title.contains("转曲恢复"));
    }

    #[test]
    fn parses_deepseek_sse_content_reasoning_and_done() {
        let mut model = "deepseek-chat".to_string();
        let mut content = String::new();
        let mut reasoning = String::new();

        let lines = [
            ": keep-alive",
            r#"data: {"model":"deepseek-reasoner","choices":[{"delta":{"reasoning_content":"先检查出血"}}]}"#,
            r#"data: {"choices":[{"delta":{"content":"常规印刷预留 3 mm 出血。"}}]}"#,
            "data: [DONE]",
        ];

        let mut finished = false;
        for line in lines {
            if let Some(is_done) = parse_sse_line(line, &mut model, |c, r, _| {
                content.push_str(c);
                reasoning.push_str(r);
            }) {
                if is_done {
                    finished = true;
                    break;
                }
            }
        }
        assert!(finished);
        assert_eq!(model, "deepseek-reasoner");
        assert_eq!(reasoning, "先检查出血");
        assert_eq!(content, "常规印刷预留 3 mm 出血。");
    }

    #[test]
    fn retrieves_grid_systems_knowledge_base_sections() {
        let roots = [Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")];
        let van_de_graaf = search_local_docs(&roots, "范德格拉夫 2:3:4:6 边距", 3);
        assert!(
            van_de_graaf
                .iter()
                .any(|d| d.source.starts_with("grid-systems/") && d.title.contains("范德格拉夫")),
            "expected Van de Graaf canon chunk, got: {van_de_graaf:?}"
        );

        let swiss = search_local_docs(&roots, "瑞士 基线网格 行距 公式", 3);
        assert!(
            swiss.iter().any(|d| d.source.starts_with("grid-systems/")
                && (d.title.contains("基线") || d.excerpt.contains("基线"))),
            "expected Swiss baseline math chunk, got: {swiss:?}"
        );

        let gerstner = search_local_docs(&roots, "Karl Gerstner 58 复合网格", 3);
        assert!(
            gerstner
                .iter()
                .any(|d| d.source.starts_with("grid-systems/") && d.title.contains("58")),
            "expected Gerstner 58-unit grid chunk, got: {gerstner:?}"
        );

        let cjk = search_local_docs(&roots, "CLREQ 中文 天头 地脚 订口", 3);
        assert!(
            cjk.iter()
                .any(|d| d.source.starts_with("grid-systems/") && d.source.contains("04-cjk")),
            "expected CJK CLREQ chunk, got: {cjk:?}"
        );
    }
}
