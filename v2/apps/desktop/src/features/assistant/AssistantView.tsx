import {
  BookOpen,
  ChevronsUpDown,
  KeyRound,
  Save,
  Search,
  Send,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import { AppleSwitch } from "../../components/AppleSwitch";
import {
  askAssistant,
  searchAssistantDocs,
  type AssistantConfigUpdate,
  type AssistantConfigView,
  type ChatMessage,
  type DocSnippet,
  type ProviderPreset,
} from "../../lib/assistant";

interface AssistantViewProps {
  config: AssistantConfigView | null;
  onSaveConfig: (update: AssistantConfigUpdate) => Promise<void>;
  onNotify: (msg: string) => void;
}

interface ThreadTurn {
  id: string;
  role: "user" | "assistant";
  content: string;
  model?: string;
  docs?: DocSnippet[];
}

const QUICK_PROMPTS = [
  "自动保存三级核验怎么使用？",
  "Illustrator 转曲还原如何联动本地字体？",
  "如何配置时区独立启动与代理？",
  "印前输出需要注意哪些色彩与出血规范？",
];

export function AssistantView({
  config,
  onSaveConfig,
  onNotify,
}: AssistantViewProps) {
  const [preset, setPreset] = useState<ProviderPreset>("deepseek");
  const [baseUrl, setBaseUrl] = useState("https://api.deepseek.com/v1");
  const [model, setModel] = useState("deepseek-chat");
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [includeDocs, setIncludeDocs] = useState(true);
  const [systemPromptExtra, setSystemPromptExtra] = useState("");
  const [saving, setSaving] = useState(false);

  const [question, setQuestion] = useState("");
  const [sending, setSending] = useState(false);
  const [searchingDocs, setSearchingDocs] = useState(false);
  const [thread, setThread] = useState<ThreadTurn[]>([]);
  const [docHits, setDocHits] = useState<DocSnippet[]>([]);

  useEffect(() => {
    if (!config) return;
    setPreset(config.provider_preset);
    setBaseUrl(config.base_url);
    setModel(config.model);
    setIncludeDocs(config.include_local_docs);
    setSystemPromptExtra(config.system_prompt_extra);
  }, [config]);

  const handlePresetChange = (next: ProviderPreset) => {
    setPreset(next);
    if (next === "deepseek") {
      setBaseUrl("https://api.deepseek.com/v1");
      if (!model || !model.startsWith("deepseek")) {
        setModel("deepseek-chat");
      }
    }
  };

  const handleSave = async (clearKey = false) => {
    setSaving(true);
    try {
      await onSaveConfig({
        provider_preset: preset,
        base_url: baseUrl,
        model,
        api_key: clearKey ? "" : apiKeyInput.trim() ? apiKeyInput.trim() : null,
        include_local_docs: includeDocs,
        system_prompt_extra: systemPromptExtra,
      });
      setApiKeyInput("");
      onNotify(clearKey ? "已清除 API Key" : "助手配置已保存");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "保存配置失败");
    } finally {
      setSaving(false);
    }
  };

  const handleOfflineDocSearch = async (text?: string) => {
    const q = (text ?? question).trim();
    if (!q) return;
    setSearchingDocs(true);
    try {
      const hits = await searchAssistantDocs(q, 5);
      setDocHits(hits);
      if (hits.length === 0) {
        onNotify("未检索到匹配的本机文档");
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "文档检索失败");
    } finally {
      setSearchingDocs(false);
    }
  };

  const handleAsk = async (text?: string) => {
    const prompt = (text ?? question).trim();
    if (!prompt || sending) return;
    const history: ChatMessage[] = thread.slice(-10).map((t) => ({
      role: t.role,
      content: t.content,
    }));

    const userTurn: ThreadTurn = {
      id: `u-${Date.now()}`,
      role: "user",
      content: prompt,
    };
    setThread((prev) => [...prev, userTurn]);
    setQuestion("");
    setSending(true);
    try {
      const reply = await askAssistant(prompt, history);
      setThread((prev) => [
        ...prev,
        {
          id: `a-${Date.now()}`,
          role: "assistant",
          content: reply.answer,
          model: reply.model,
          docs: reply.referenced_docs,
        },
      ]);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "请求失败";
      onNotify(msg);
      // Automatically fall back to offline doc search when API key is missing
      const hits = await searchAssistantDocs(prompt, 4).catch(() => []);
      setDocHits(hits);
      setThread((prev) => [
        ...prev,
        {
          id: `e-${Date.now()}`,
          role: "assistant",
          content:
            hits.length > 0
              ? `${msg}。已为您检索到 ${hits.length} 条相关本机文档参考，详见下方。`
              : msg,
          docs: hits,
        },
      ]);
    } finally {
      setSending(false);
    }
  };

  return (
    <div className="space-y-5">
      {/* BYOK Model Settings Group */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            模型接入（BYOK）
          </h2>
          <span
            className={`text-[11.5px] font-medium ${
              config?.has_api_key
                ? "text-[var(--apple-green)]"
                : "text-[var(--ink-muted)]"
            }`}
          >
            {config?.has_api_key
              ? `已配置 (${config.api_key_masked ?? "••••"})`
              : "未配置 API Key"}
          </span>
        </div>

        <div className="apple-group">
          <div className="apple-row justify-between gap-4">
            <span className="flex items-center gap-2.5 text-[13px] font-medium text-[var(--ink-primary)]">
              <AppleIconBadge icon={Sparkles} tone="indigo" size="sm" />
              <span>接口预设</span>
            </span>
            <div className="relative inline-flex items-center">
              <select
                value={preset}
                onChange={(e) => handlePresetChange(e.target.value as ProviderPreset)}
                className="apple-select h-8 pr-7 pl-2.5 text-[12.5px]"
              >
                <option value="deepseek">DeepSeek 官方接口</option>
                <option value="openai_compatible">OpenAI 兼容接口</option>
              </select>
              <ChevronsUpDown
                className="pointer-events-none absolute right-2 h-3.5 w-3.5 text-[var(--ink-muted)]"
                strokeWidth={2}
              />
            </div>
          </div>

          <div className="apple-row justify-between gap-4">
            <span className="flex items-center gap-2.5 text-[13px] font-medium text-[var(--ink-primary)]">
              <KeyRound className="h-3.5 w-3.5 text-[var(--ink-muted)]" strokeWidth={1.9} />
              <span>API Key</span>
            </span>
            <div className="flex min-w-0 flex-1 items-center justify-end gap-2">
              <input
                type="password"
                value={apiKeyInput}
                onChange={(e) => setApiKeyInput(e.target.value)}
                placeholder={config?.api_key_masked ?? "输入您的 API Key（仅存本机）"}
                className="apple-input h-8 w-full max-w-[300px] px-2.5 font-mono text-[12px]"
              />
              {config?.has_api_key && (
                <button
                  type="button"
                  onClick={() => void handleSave(true)}
                  disabled={saving}
                  title="清除已保存密钥"
                  className="apple-btn apple-btn-ghost h-8 w-8 p-0 text-[var(--apple-red)]"
                >
                  <Trash2 className="h-3.5 w-3.5" strokeWidth={1.8} />
                </button>
              )}
            </div>
          </div>

          <div className="apple-row justify-between gap-4">
            <span className="text-[13px] font-medium text-[var(--ink-primary)]">
              接口地址
            </span>
            <input
              type="url"
              value={baseUrl}
              onChange={(e) => setBaseUrl(e.target.value)}
              placeholder="https://api.deepseek.com/v1"
              className="apple-input h-8 w-full max-w-[340px] px-2.5 font-mono text-[12px]"
            />
          </div>

          <div className="apple-row justify-between gap-4">
            <span className="text-[13px] font-medium text-[var(--ink-primary)]">
              模型名称
            </span>
            <div className="flex items-center gap-2">
              <input
                type="text"
                value={model}
                onChange={(e) => setModel(e.target.value)}
                placeholder="deepseek-chat"
                className="apple-input h-8 w-[190px] px-2.5 font-mono text-[12px]"
              />
              <button
                type="button"
                onClick={() => setModel("deepseek-chat")}
                className="apple-btn apple-btn-ghost h-7 px-2 font-mono text-[11px]"
              >
                chat
              </button>
              <button
                type="button"
                onClick={() => setModel("deepseek-reasoner")}
                className="apple-btn apple-btn-ghost h-7 px-2 font-mono text-[11px]"
              >
                reasoner
              </button>
            </div>
          </div>

          <div className="apple-row justify-between gap-4">
            <span className="text-[13px] font-medium text-[var(--ink-primary)]">
              自动检索本机工具箱文档
            </span>
            <AppleSwitch
              checked={includeDocs}
              onChange={setIncludeDocs}
              aria-label="自动检索本机工具箱文档"
            />
          </div>

          <div className="apple-row justify-end py-2.5">
            <button
              type="button"
              onClick={() => void handleSave(false)}
              disabled={saving}
              className="apple-btn apple-btn-primary h-8 px-4 text-[12.5px]"
            >
              <Save className="h-3.5 w-3.5" strokeWidth={1.9} />
              <span>{saving ? "保存中…" : "保存配置"}</span>
            </button>
          </div>
        </div>
      </section>

      {/* Interactive Assistant & Local Docs Panel */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            工具与设计问答
          </h2>
          {thread.length > 0 && (
            <button
              type="button"
              onClick={() => {
                setThread([]);
                setDocHits([]);
              }}
              className="text-[11.5px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
            >
              清空对话
            </button>
          )}
        </div>

        <div className="apple-group-padded space-y-4 p-4">
          {/* Quick Prompt Pills */}
          <div className="flex flex-wrap gap-1.5">
            {QUICK_PROMPTS.map((item) => (
              <button
                key={item}
                type="button"
                onClick={() =>
                  config?.has_api_key
                    ? void handleAsk(item)
                    : void handleOfflineDocSearch(item)
                }
                className="rounded-full bg-[var(--bg-pill-search)] px-3 py-1 text-[12px] text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-row-hover)] hover:text-[var(--ink-primary)]"
              >
                {item}
              </button>
            ))}
          </div>

          {/* Conversation Thread */}
          {thread.length > 0 && (
            <div className="max-h-[340px] space-y-3 overflow-y-auto border-t border-[var(--divider)] pt-3">
              {thread.map((turn) => (
                <div
                  key={turn.id}
                  className={`flex flex-col ${
                    turn.role === "user" ? "items-end" : "items-start"
                  }`}
                >
                  <div
                    className={`max-w-[85%] rounded-[14px] px-3.5 py-2.5 text-[13px] leading-relaxed whitespace-pre-wrap ${
                      turn.role === "user"
                        ? "bg-[var(--apple-blue)] text-white"
                        : "bg-[var(--bg-group-elevated)] text-[var(--ink-primary)] ring-1 ring-[var(--border-group)]"
                    }`}
                  >
                    {turn.content}
                  </div>
                  {turn.docs && turn.docs.length > 0 && (
                    <div className="mt-1.5 flex flex-wrap gap-1.5">
                      {turn.docs.map((d, i) => (
                        <span
                          key={`${d.source}-${i}`}
                          className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-pill-search)] px-2.5 py-0.5 font-mono text-[10.5px] text-[var(--ink-muted)]"
                        >
                          <BookOpen className="h-3 w-3" strokeWidth={1.8} />
                          <span>
                            {d.source} · {d.title}
                          </span>
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}

          {/* Input Bar */}
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void handleAsk();
            }}
            className="flex items-center gap-2 border-t border-[var(--divider)] pt-3"
          >
            <input
              type="text"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              placeholder="输入工具用法或设计问题…"
              className="apple-input h-9 flex-1 px-3 text-[13px]"
            />
            <button
              type="button"
              onClick={() => void handleOfflineDocSearch()}
              disabled={searchingDocs || !question.trim()}
              className="apple-btn apple-btn-secondary h-9 shrink-0 px-3 text-[12.5px]"
            >
              <Search className="h-3.5 w-3.5" strokeWidth={1.9} />
              <span>查文档</span>
            </button>
            <button
              type="submit"
              disabled={sending || !question.trim()}
              className="apple-btn apple-btn-primary h-9 shrink-0 px-4 text-[12.5px]"
            >
              <Send className="h-3.5 w-3.5" strokeWidth={1.9} />
              <span>{sending ? "生成中…" : "发送"}</span>
            </button>
          </form>

          {/* Local Docs Search Results */}
          {docHits.length > 0 && (
            <div className="space-y-2 border-t border-[var(--divider)] pt-3">
              <p className="text-[11.5px] font-medium text-[var(--ink-secondary)]">
                本机知识库匹配片段
              </p>
              <div className="space-y-2">
                {docHits.map((doc, idx) => (
                  <div
                    key={`${doc.source}-${idx}`}
                    className="rounded-[10px] bg-[var(--bg-group-elevated)] p-3 ring-1 ring-[var(--border-group)]"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[12.5px] font-medium text-[var(--ink-primary)]">
                        {doc.title}
                      </span>
                      <span className="font-mono text-[11px] text-[var(--ink-muted)]">
                        {doc.source}
                      </span>
                    </div>
                    <p className="mt-1 line-clamp-3 text-[12px] text-[var(--ink-secondary)]">
                      {doc.excerpt}
                    </p>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
