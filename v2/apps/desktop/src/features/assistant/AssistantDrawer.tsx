import {
  BookOpen,
  ChevronDown,
  ChevronRight,
  ExternalLink,
  KeyRound,
  Minimize2,
  PanelRight,
  Pin,
  PinOff,
  Save,
  Search,
  Send,
  Settings2,
  Sparkles,
  Square,
  Trash2,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import { AppleSwitch } from "../../components/AppleSwitch";
import {
  askAssistantStream,
  cancelAssistantStream,
  searchAssistantDocs,
  type AssistantConfigUpdate,
  type AssistantConfigView,
  type ChatMessage,
  type DocSnippet,
  type ProviderPreset,
} from "../../lib/assistant";

export type AssistantSurfaceMode = "docked" | "compact" | "window";

interface AssistantDrawerProps {
  mode: AssistantSurfaceMode;
  open: boolean;
  pageContextLabel?: string;
  config: AssistantConfigView | null;
  pinned?: boolean;
  onSaveConfig: (update: AssistantConfigUpdate) => Promise<void>;
  onClose: () => void;
  onToggleSurfaceMode?: () => void;
  onPopOutWindow?: () => void;
  onTogglePin?: () => void;
  onNotify: (msg: string) => void;
}

interface ThreadTurn {
  id: string;
  role: "user" | "assistant";
  content: string;
  reasoning?: string;
  model?: string;
  docs?: DocSnippet[];
  streaming?: boolean;
}

function promptsForContext(label?: string): string[] {
  if (!label) {
    return [
      "自动保存守护如何与 Illustrator 实时同步？",
      "转曲还原如何联动未安装本地字体？",
      "如何安全清理 Adobe 与系统缓存？",
    ];
  }
  if (label.includes("转曲")) {
    return [
      "转曲还原如何联动未安装本地字体？",
      "识别后原矢量轮廓备份在哪里？",
      "合并文本框时怎么保留原有样式？",
    ];
  }
  if (label.includes("自动保存")) {
    return [
      "自动保存周期修改后需要重启 Illustrator 吗？",
      "三级证据核验 L0–L3 分别代表什么？",
      "为什么未命名草稿不会被静默保存？",
    ];
  }
  if (label.includes("字体")) {
    return [
      "会话临时激活与系统安装字体有什么区别？",
      "字体架如何同步给 Illustrator 插件比对？",
    ];
  }
  if (label.includes("清理") || label.includes("工作台")) {
    return [
      "哪些 Adobe 缓存可以安全移入废纸篓？",
      "如何开启设备监测桌面悬浮条 HUD？",
      "如何配置连续专注休息提醒周期？",
    ];
  }
  if (label.includes("环境") || label.includes("AI")) {
    return [
      "时区独立注入会修改 macOS 系统时间吗？",
      "如何切换 DeepSeek 对话与深度推理模型？",
    ];
  }
  return [
    "自动保存守护如何与 Illustrator 实时同步？",
    "转曲还原如何联动未安装本地字体？",
    "印前输出出血与纯黑文字规范是什么？",
  ];
}

export function AssistantDrawer({
  mode,
  open,
  pageContextLabel,
  config,
  pinned = true,
  onSaveConfig,
  onClose,
  onToggleSurfaceMode,
  onPopOutWindow,
  onTogglePin,
  onNotify,
}: AssistantDrawerProps) {
  const [showSettings, setShowSettings] = useState(false);
  const [preset, setPreset] = useState<ProviderPreset>("deepseek");
  const [baseUrl, setBaseUrl] = useState("https://api.deepseek.com/v1");
  const [model, setModel] = useState("deepseek-chat");
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [includeDocs, setIncludeDocs] = useState(true);
  const [systemPromptExtra, setSystemPromptExtra] = useState("");
  const [saving, setSaving] = useState(false);

  const [question, setQuestion] = useState("");
  const [streamingReqId, setStreamingReqId] = useState<string | null>(null);
  const [searchingDocs, setSearchingDocs] = useState(false);
  const [thread, setThread] = useState<ThreadTurn[]>([]);
  const [expandedReasoning, setExpandedReasoning] = useState<
    Record<string, boolean>
  >({});

  const scrollRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!config) return;
    setPreset(config.provider_preset);
    setBaseUrl(config.base_url);
    setModel(config.model);
    setIncludeDocs(config.include_local_docs);
    setSystemPromptExtra(config.system_prompt_extra);
  }, [config]);

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [thread, showSettings]);

  const quickPrompts = useMemo(
    () => promptsForContext(pageContextLabel),
    [pageContextLabel]
  );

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
      setShowSettings(false);
      onNotify(clearKey ? "已清除 API Key" : "模型接入配置已保存");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "保存配置失败");
    } finally {
      setSaving(false);
    }
  };

  const handleOfflineDocSearch = async (text?: string) => {
    const q = (text ?? question).trim();
    if (!q || searchingDocs) return;
    setSearchingDocs(true);
    const userTurnId = `u-${Date.now()}`;
    const docTurnId = `d-${Date.now() + 1}`;
    setThread((prev) => [
      ...prev,
      { id: userTurnId, role: "user", content: q },
    ]);
    setQuestion("");
    try {
      const hits = await searchAssistantDocs(q, 5);
      setThread((prev) => [
        ...prev,
        {
          id: docTurnId,
          role: "assistant",
          content:
            hits.length > 0
              ? `已在本机工具箱手册中检索到 ${hits.length} 条相关内容：`
              : "未检索到匹配的本机文档片段，可尝试更换关键词或配置 DeepSeek API 发起在线问答。",
          docs: hits,
        },
      ]);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "文档检索失败");
    } finally {
      setSearchingDocs(false);
    }
  };

  const handleAsk = async (text?: string) => {
    const prompt = (text ?? question).trim();
    if (!prompt || streamingReqId) return;

    const history: ChatMessage[] = thread
      .filter((t) => !t.streaming && t.content.trim().length > 0)
      .slice(-10)
      .map((t) => ({ role: t.role, content: t.content }));

    const reqId = `req-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    const userId = `u-${Date.now()}`;
    const asstId = `a-${Date.now() + 1}`;

    setThread((prev) => [
      ...prev,
      { id: userId, role: "user", content: prompt },
      {
        id: asstId,
        role: "assistant",
        content: "",
        reasoning: "",
        streaming: true,
      },
    ]);
    setQuestion("");
    setStreamingReqId(reqId);

    try {
      const reply = await askAssistantStream(
        reqId,
        prompt,
        history,
        pageContextLabel ?? null,
        (chunk) => {
          setThread((prev) =>
            prev.map((turn) =>
              turn.id === asstId
                ? {
                    ...turn,
                    content: turn.content + chunk.content_delta,
                    reasoning: (turn.reasoning ?? "") + chunk.reasoning_delta,
                    model: chunk.model ?? turn.model,
                  }
                : turn
            )
          );
        }
      );

      setThread((prev) =>
        prev.map((turn) =>
          turn.id === asstId
            ? {
                ...turn,
                content: reply.answer || turn.content || "（已中止生成）",
                model: reply.model,
                docs: reply.referenced_docs,
                streaming: false,
              }
            : turn
        )
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : "请求失败";
      onNotify(msg);
      const hits = await searchAssistantDocs(prompt, 4).catch(() => []);
      setThread((prev) =>
        prev.map((turn) =>
          turn.id === asstId
            ? {
                ...turn,
                content:
                  hits.length > 0
                    ? `${msg}。已自动为您检索到 ${hits.length} 条本机使用手册参考：`
                    : msg,
                docs: hits,
                streaming: false,
              }
            : turn
        )
      );
    } finally {
      setStreamingReqId(null);
    }
  };

  const handleStopStream = async () => {
    if (!streamingReqId) return;
    await cancelAssistantStream(streamingReqId);
  };

  if (!open && mode !== "window") {
    return null;
  }

  const containerClass =
    mode === "window"
      ? "flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--ink-primary)]"
      : mode === "compact"
        ? "apple-glass-sidebar fixed right-4 bottom-4 z-40 flex h-[540px] w-[372px] max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-[22px]"
        : "apple-glass-sidebar fixed top-[10px] right-[10px] bottom-[10px] z-40 flex w-[388px] max-w-[calc(100vw-20px)] flex-col overflow-hidden rounded-[22px]";

  const panelBody = (
    <>
      {/* Glass Header (draggable when running as standalone OS floating window) */}
      <header
        data-tauri-drag-region={mode === "window" ? true : undefined}
        className="flex h-[52px] shrink-0 items-center justify-between gap-2 border-b border-[var(--divider)] px-4 select-none"
      >
        <div className="flex min-w-0 items-center gap-2.5">
          <AppleIconBadge icon={Sparkles} tone="indigo" size="sm" />
          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              <span className="truncate text-[13.5px] font-semibold tracking-[-0.01em] text-[var(--ink-primary)]">
                智能助手
              </span>
              {pageContextLabel && mode !== "window" && (
                <span className="truncate rounded-full bg-[var(--bg-pill-search)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--ink-secondary)]">
                  {pageContextLabel}
                </span>
              )}
            </div>
            <p className="truncate text-[10.5px] text-[var(--ink-muted)]">
              {config?.has_api_key
                ? `${config.model} · 已接入`
                : "离线手册检索 · 可接入 DeepSeek"}
            </p>
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          {mode !== "window" && onPopOutWindow && (
            <button
              type="button"
              onClick={onPopOutWindow}
              title="弹出独立桌面常驻悬浮窗"
              aria-label="弹出独立桌面常驻悬浮窗"
              className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-row-hover)] hover:text-[var(--ink-primary)]"
            >
              <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.9} />
            </button>
          )}
          {mode !== "window" && onToggleSurfaceMode && (
            <button
              type="button"
              onClick={onToggleSurfaceMode}
              title={mode === "docked" ? "切换为紧凑浮窗" : "切换为右侧抽屉"}
              aria-label={mode === "docked" ? "切换为紧凑浮窗" : "切换为右侧抽屉"}
              className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-row-hover)] hover:text-[var(--ink-primary)]"
            >
              {mode === "docked" ? (
                <Minimize2 className="h-3.5 w-3.5" strokeWidth={1.9} />
              ) : (
                <PanelRight className="h-3.5 w-3.5" strokeWidth={1.9} />
              )}
            </button>
          )}
          {mode === "window" && onTogglePin && (
            <button
              type="button"
              onClick={onTogglePin}
              title={pinned ? "取消窗口置顶" : "保持窗口置顶"}
              aria-label={pinned ? "取消窗口置顶" : "保持窗口置顶"}
              className={`flex h-7 w-7 items-center justify-center rounded-full transition-colors ${
                pinned
                  ? "bg-[var(--apple-blue-soft)] text-[var(--apple-blue-ink)]"
                  : "text-[var(--ink-secondary)] hover:bg-[var(--bg-row-hover)]"
              }`}
            >
              {pinned ? (
                <Pin className="h-3.5 w-3.5" strokeWidth={1.9} />
              ) : (
                <PinOff className="h-3.5 w-3.5" strokeWidth={1.9} />
              )}
            </button>
          )}
          <button
            type="button"
            onClick={() => setShowSettings((s) => !s)}
            title="模型与 API 配置"
            aria-label="模型与 API 配置"
            className={`flex h-7 w-7 items-center justify-center rounded-full transition-colors ${
              showSettings
                ? "bg-[var(--apple-blue-soft)] text-[var(--apple-blue-ink)]"
                : "text-[var(--ink-secondary)] hover:bg-[var(--bg-row-hover)] hover:text-[var(--ink-primary)]"
            }`}
          >
            <Settings2 className="h-3.5 w-3.5" strokeWidth={1.9} />
          </button>
          {thread.length > 0 && !showSettings && (
            <button
              type="button"
              onClick={() => setThread([])}
              title="清空当前对话"
              aria-label="清空当前对话"
              className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-row-hover)] hover:text-[var(--ink-primary)]"
            >
              <Trash2 className="h-3.5 w-3.5" strokeWidth={1.9} />
            </button>
          )}
          <button
            type="button"
            onClick={onClose}
            title="收起助手"
            aria-label="收起助手"
            className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-row-hover)] hover:text-[var(--ink-primary)]"
          >
            <X className="h-3.5 w-3.5" strokeWidth={2} />
          </button>
        </div>
      </header>

      {/* Main Scrollable Body: Settings Disclosure OR Conversation Thread */}
      <div
        ref={scrollRef}
        className="min-h-0 flex-1 overflow-y-auto px-4 py-3.5"
      >
        <AnimatePresence mode="wait" initial={false}>
          {showSettings ? (
            <motion.div
              key="settings"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ type: "spring", stiffness: 420, damping: 34 }}
              className="space-y-3"
            >
              <div className="apple-group">
                <div className="apple-row justify-between gap-2">
                  <span className="text-[12.5px] font-medium text-[var(--ink-primary)]">
                    接口预设
                  </span>
                  <select
                    value={preset}
                    onChange={(e) =>
                      handlePresetChange(e.target.value as ProviderPreset)
                    }
                    className="apple-input h-7 max-w-[175px] px-2 text-[12px]"
                  >
                    <option value="deepseek">DeepSeek 官方</option>
                    <option value="openai_compatible">OpenAI 兼容</option>
                  </select>
                </div>

                <div className="apple-row flex-col items-stretch gap-1.5 py-2.5">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-1.5 text-[12px] font-medium text-[var(--ink-primary)]">
                      <KeyRound
                        className="h-3.5 w-3.5 text-[var(--ink-muted)]"
                        strokeWidth={1.8}
                      />
                      <span>API Key</span>
                    </span>
                    <span className="font-mono text-[11px] text-[var(--ink-muted)]">
                      {config?.api_key_masked ?? "未配置"}
                    </span>
                  </div>
                  <input
                    type="password"
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                    placeholder={
                      config?.has_api_key
                        ? "留空保持当前密钥，或输入新密钥替换"
                        : "输入 DeepSeek API Key（仅存本机）"
                    }
                    className="apple-input h-8 w-full px-2.5 text-[12px]"
                  />
                </div>

                <div className="apple-row flex-col items-stretch gap-1.5 py-2.5">
                  <span className="text-[12px] font-medium text-[var(--ink-primary)]">
                    接口地址
                  </span>
                  <input
                    type="text"
                    value={baseUrl}
                    onChange={(e) => setBaseUrl(e.target.value)}
                    className="apple-input h-8 w-full font-mono text-[11.5px]"
                  />
                </div>

                <div className="apple-row flex-col items-stretch gap-1.5 py-2.5">
                  <div className="flex items-center justify-between">
                    <span className="text-[12px] font-medium text-[var(--ink-primary)]">
                      模型名称
                    </span>
                    <div className="flex items-center gap-1">
                      <button
                        type="button"
                        onClick={() => setModel("deepseek-chat")}
                        className={`rounded-full px-2 py-0.5 text-[11px] font-medium transition-colors ${
                          model === "deepseek-chat"
                            ? "bg-[var(--apple-blue)] text-white"
                            : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)]"
                        }`}
                      >
                        chat
                      </button>
                      <button
                        type="button"
                        onClick={() => setModel("deepseek-reasoner")}
                        className={`rounded-full px-2 py-0.5 text-[11px] font-medium transition-colors ${
                          model === "deepseek-reasoner"
                            ? "bg-[var(--apple-blue)] text-white"
                            : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)]"
                        }`}
                      >
                        reasoner
                      </button>
                    </div>
                  </div>
                  <input
                    type="text"
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                    className="apple-input h-8 w-full font-mono text-[11.5px]"
                  />
                </div>

                <div className="apple-row justify-between gap-3">
                  <span className="text-[12.5px] font-medium text-[var(--ink-primary)]">
                    自动检索工具箱手册
                  </span>
                  <AppleSwitch
                    checked={includeDocs}
                    onChange={setIncludeDocs}
                    ariaLabel="自动检索工具箱手册"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between gap-2 pt-1">
                {config?.has_api_key ? (
                  <button
                    type="button"
                    disabled={saving}
                    onClick={() => void handleSave(true)}
                    className="apple-btn apple-btn-ghost h-8 px-2.5 text-[12px] text-[var(--apple-red)]"
                  >
                    清除密钥
                  </button>
                ) : (
                  <span />
                )}
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => setShowSettings(false)}
                    className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
                  >
                    返回对话
                  </button>
                  <button
                    type="button"
                    disabled={saving}
                    onClick={() => void handleSave(false)}
                    className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
                  >
                    <Save className="h-3.5 w-3.5" strokeWidth={1.9} />
                    <span>{saving ? "保存中…" : "保存"}</span>
                  </button>
                </div>
              </div>
            </motion.div>
          ) : (
            <motion.div
              key="chat"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              className="space-y-3"
            >
              {!config?.has_api_key && (
                <div className="flex items-center justify-between gap-2 rounded-[14px] border border-[var(--border-card)] bg-[var(--bg-card)] px-3 py-2">
                  <span className="text-[12px] text-[var(--ink-secondary)]">
                    未配置 DeepSeek API Key，当前可用离线手册检索
                  </span>
                  <button
                    type="button"
                    onClick={() => setShowSettings(true)}
                    className="apple-btn apple-btn-secondary h-6 shrink-0 px-2.5 text-[11px]"
                  >
                    去配置
                  </button>
                </div>
              )}

              {thread.length === 0 ? (
                <div className="space-y-3 pt-4">
                  <div className="space-y-1 text-center">
                    <p className="text-[13.5px] font-semibold text-[var(--ink-primary)]">
                      随时提问工具用法与设计规范
                    </p>
                    <p className="text-[11.5px] text-[var(--ink-secondary)]">
                      支持流式回答、本机使用手册引用与桌面常驻悬浮
                    </p>
                  </div>
                  <div className="space-y-1.5 pt-2">
                    {quickPrompts.map((p) => (
                      <button
                        key={p}
                        type="button"
                        onClick={() =>
                          config?.has_api_key
                            ? void handleAsk(p)
                            : void handleOfflineDocSearch(p)
                        }
                        className="flex w-full items-center justify-between gap-2 rounded-[13px] border border-[var(--border-card)] bg-[var(--bg-card)] px-3 py-2 text-left text-[12px] text-[var(--ink-primary)] transition-colors hover:bg-[var(--bg-row-hover)]"
                      >
                        <span className="line-clamp-1">{p}</span>
                        <ChevronRight
                          className="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]"
                          strokeWidth={1.8}
                        />
                      </button>
                    ))}
                  </div>
                </div>
              ) : (
                <div className="space-y-3">
                  {thread.map((turn) => {
                    const isUser = turn.role === "user";
                    const hasReasoning = Boolean(
                      turn.reasoning && turn.reasoning.trim().length > 0
                    );
                    const reasoningOpen = Boolean(expandedReasoning[turn.id]);

                    return (
                      <div
                        key={turn.id}
                        className={`flex flex-col ${
                          isUser ? "items-end" : "items-start"
                        }`}
                      >
                        <div
                          className={`max-w-[92%] rounded-[16px] px-3.5 py-2.5 text-[12.5px] leading-[1.6] ${
                            isUser
                              ? "bg-[var(--apple-blue)] text-white"
                              : "border border-[var(--border-card)] bg-[var(--bg-card)] text-[var(--ink-primary)]"
                          }`}
                        >
                          {!isUser && hasReasoning && (
                            <div className="mb-2 border-b border-[var(--divider)] pb-2">
                              <button
                                type="button"
                                onClick={() =>
                                  setExpandedReasoning((prev) => ({
                                    ...prev,
                                    [turn.id]: !prev[turn.id],
                                  }))
                                }
                                className="flex items-center gap-1 text-[11px] font-medium text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                              >
                                {reasoningOpen ? (
                                  <ChevronDown className="h-3 w-3" />
                                ) : (
                                  <ChevronRight className="h-3 w-3" />
                                )}
                                <span>深度思考过程</span>
                              </button>
                              {reasoningOpen && (
                                <p className="mt-1.5 whitespace-pre-wrap text-[11.5px] leading-[1.5] text-[var(--ink-muted)]">
                                  {turn.reasoning}
                                </p>
                              )}
                            </div>
                          )}

                          <p className="whitespace-pre-wrap break-words">
                            {turn.content ||
                              (turn.streaming ? "正在思考…" : "")}
                            {turn.streaming && (
                              <span className="ml-0.5 inline-block h-3.5 w-1.5 animate-pulse rounded-sm bg-[var(--apple-blue)] align-middle" />
                            )}
                          </p>

                          {!isUser && turn.docs && turn.docs.length > 0 && (
                            <div className="mt-2.5 space-y-1.5 border-t border-[var(--divider)] pt-2">
                              <p className="flex items-center gap-1 text-[10.5px] font-medium text-[var(--ink-muted)]">
                                <BookOpen className="h-3 w-3" strokeWidth={1.8} />
                                <span>本机手册参考</span>
                              </p>
                              {turn.docs.slice(0, 3).map((d, idx) => (
                                <div
                                  key={`${d.source}-${idx}`}
                                  className="rounded-[10px] bg-[var(--bg-pill-search)] px-2.5 py-1.5"
                                >
                                  <p className="truncate text-[11px] font-semibold text-[var(--ink-primary)]">
                                    {d.title}
                                  </p>
                                  <p className="mt-0.5 line-clamp-2 text-[11px] text-[var(--ink-secondary)]">
                                    {d.excerpt}
                                  </p>
                                </div>
                              ))}
                            </div>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Bottom Adaptive Contextual AI Bar Composer */}
      {!showSettings && (
        <div className="shrink-0 border-t border-[var(--divider)] p-3">
          <div className="flex items-center gap-1.5 rounded-[16px] border border-[var(--border-card)] bg-[var(--bg-card)] p-1.5 shadow-sm">
            <input
              type="text"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  if (config?.has_api_key) {
                    void handleAsk();
                  } else {
                    void handleOfflineDocSearch();
                  }
                }
              }}
              placeholder="输入工具用法或设计问题…"
              className="min-w-0 flex-1 bg-transparent px-2 text-[12.5px] text-[var(--ink-primary)] outline-none placeholder:text-[var(--ink-muted)]"
            />
            <button
              type="button"
              disabled={!question.trim() || searchingDocs || Boolean(streamingReqId)}
              onClick={() => void handleOfflineDocSearch()}
              title="仅检索本机手册"
              className="apple-btn apple-btn-ghost h-7 shrink-0 px-2 text-[11.5px]"
            >
              <Search className="h-3.5 w-3.5" strokeWidth={1.8} />
            </button>
            {streamingReqId ? (
              <button
                type="button"
                onClick={() => void handleStopStream()}
                className="inline-flex h-7 shrink-0 items-center gap-1 rounded-[10px] bg-[var(--apple-red)] px-2.5 text-[11.5px] font-medium text-white"
              >
                <Square className="h-2.5 w-2.5 fill-current" />
                <span>停止</span>
              </button>
            ) : (
              <button
                type="button"
                disabled={!question.trim()}
                onClick={() => void handleAsk()}
                className="apple-btn apple-btn-primary h-7 shrink-0 px-2.5 text-[11.5px]"
              >
                <Send className="h-3 w-3" strokeWidth={2} />
                <span>发送</span>
              </button>
            )}
          </div>
        </div>
      )}
    </>
  );

  if (mode === "window") {
    return <div className={containerClass}>{panelBody}</div>;
  }

  return (
    <motion.aside
      layout
      initial={{ opacity: 0, x: 24, scale: 0.98 }}
      animate={{ opacity: 1, x: 0, scale: 1 }}
      exit={{ opacity: 0, x: 24, scale: 0.98 }}
      transition={{ type: "spring", stiffness: 420, damping: 34 }}
      className={containerClass}
      aria-label="全局智能助手"
    >
      {panelBody}
    </motion.aside>
  );
}
