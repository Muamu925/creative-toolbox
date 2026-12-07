import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Clock,
  FileCheck2,
  HardDrive,
  Plus,
  RefreshCw,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import { AppleSwitch } from "../../components/AppleSwitch";
import { SegmentedTabs } from "../../components/SegmentedTabs";
import {
  clearIdleAutosaveEvents,
  deleteIdleAutosaveRule,
  getIdleAutosaveState,
  listenAutosaveSnapshotUpdates,
  listenIdleAutosaveEvents,
  saveIdleAutosaveConfig,
  upsertIdleAutosaveRule,
  type AutosaveDocumentView,
  type AutosaveSnapshot,
  type IdleGuardMode,
  type IdleRule,
  type IdleRuntimeSnapshot,
} from "../../lib/autosave";

interface AutosaveGuardViewProps {
  platform?: string;
  snapshot: AutosaveSnapshot | null;
  loading: boolean;
  onRefresh: () => void;
  onToggleVerify: (doc: AutosaveDocumentView, nextVerified: boolean) => void;
  onSaveGuardConfig: (
    enabled: boolean,
    intervalMinutes: number,
    onlySavedDocuments: boolean
  ) => void;
}

type FilterMode = "all" | "attention" | "verified";

function formatFileSize(bytes?: number | null): string {
  if (bytes == null) return "未检测到文件";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatUnixTime(ts?: number | null): string {
  if (!ts) return "--";
  const d = new Date(ts * 1000);
  if (Number.isNaN(d.getTime())) return "--";
  return d.toLocaleString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

function evidenceBadge(doc: AutosaveDocumentView): {
  label: string;
  className: string;
} {
  if (doc.reopen_verified) {
    return {
      label: "L3 重开已核验",
      className:
        "bg-[var(--apple-green-soft)] text-[var(--apple-green)] ring-1 ring-[var(--apple-green-border)]",
    };
  }
  if (doc.status === "updated") {
    return {
      label: doc.disk_exists ? "L2 磁盘已更新" : "L2 曾观察到写入",
      className:
        "bg-[var(--apple-blue-soft)] text-[var(--apple-blue-ink)] ring-1 ring-[var(--apple-blue-border)]",
    };
  }
  if (doc.status === "unconfirmed") {
    return {
      label: "L1 写入待确认",
      className:
        "bg-[var(--apple-orange-soft)] text-[var(--apple-orange)] ring-1 ring-[var(--apple-orange-border)]",
    };
  }
  if (doc.status === "requested") {
    return {
      label: "L1 已发请求",
      className: "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)]",
    };
  }
  return {
    label: "L0 已记录",
    className: "bg-[var(--bg-pill-search)] text-[var(--ink-muted)]",
  };
}

export function AutosaveGuardView({
  platform,
  snapshot,
  loading,
  onRefresh,
  onToggleVerify,
  onSaveGuardConfig,
}: AutosaveGuardViewProps) {
  const [filter, setFilter] = useState<FilterMode>("all");
  const [idleState, setIdleState] = useState<IdleRuntimeSnapshot | null>(null);
  const [idleBusy, setIdleBusy] = useState(false);
  const [idleMsg, setIdleMsg] = useState<string | null>(null);
  const [showAddRule, setShowAddRule] = useState(false);
  const [customAppName, setCustomAppName] = useState("");
  const [customPattern, setCustomPattern] = useState("");
  const [customIntervalMins, setCustomIntervalMins] = useState("3");
  const [customIdleSecs, setCustomIdleSecs] = useState("3");

  useEffect(() => {
    let active = true;
    const fetchIdle = async () => {
      try {
        const snap = await getIdleAutosaveState();
        if (active && snap) setIdleState(snap);
      } catch {
        // ignore in web preview
      }
    };
    void fetchIdle();
    let unlisten: (() => void) | null = null;
    let unlistenSnap: (() => void) | null = null;
    void listenIdleAutosaveEvents(() => {
      void fetchIdle();
      onRefresh();
    }).then((fn) => {
      unlisten = fn;
    });
    void listenAutosaveSnapshotUpdates(() => {
      onRefresh();
    }).then((fn) => {
      unlistenSnap = fn;
    });
    return () => {
      active = false;
      if (unlisten) unlisten();
      if (unlistenSnap) unlistenSnap();
    };
  }, [onRefresh]);

  useEffect(() => {
    if (!idleState?.config.master_enabled) return;
    const timer = window.setInterval(() => {
      void getIdleAutosaveState()
        .then((snap) => {
          if (snap) setIdleState(snap);
        })
        .catch(() => {});
    }, 3000);
    return () => window.clearInterval(timer);
  }, [idleState?.config.master_enabled]);

  const handleSaveIdleMaster = async (
    masterEnabled: boolean,
    globalMode: IdleGuardMode
  ) => {
    setIdleBusy(true);
    setIdleMsg(null);
    try {
      const next = await saveIdleAutosaveConfig(masterEnabled, globalMode);
      setIdleState(next);
    } catch (err) {
      setIdleMsg(err instanceof Error ? err.message : "保存闲时守护配置失败");
    } finally {
      setIdleBusy(false);
    }
  };

  const handleUpdateIdleRule = async (rule: IdleRule) => {
    setIdleBusy(true);
    setIdleMsg(null);
    try {
      const next = await upsertIdleAutosaveRule(rule);
      setIdleState(next);
    } catch (err) {
      setIdleMsg(err instanceof Error ? err.message : "更新应用规则失败");
    } finally {
      setIdleBusy(false);
    }
  };

  const handleAddCustomRule = async () => {
    const name = customAppName.trim();
    if (!name) return;
    const id = name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "") || `app-${Date.now()}`;
    const patterns = (customPattern.trim() || name)
      .split(/[,，\s]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    await handleUpdateIdleRule({
      id,
      app_name: name,
      match_patterns: patterns,
      enabled: true,
      mode: "autosave",
      min_interval_secs: Math.max(30, Number(customIntervalMins || "3") * 60),
      idle_threshold_secs: Math.max(2, Number(customIdleSecs || "3")),
      skip_untitled_windows: true,
      skip_when_aip_active: false,
    });
    setCustomAppName("");
    setCustomPattern("");
    setShowAddRule(false);
  };

  const handleDeleteIdleRule = async (ruleId: string) => {
    setIdleBusy(true);
    try {
      setIdleState(await deleteIdleAutosaveRule(ruleId));
    } catch (err) {
      setIdleMsg(err instanceof Error ? err.message : "删除规则失败");
    } finally {
      setIdleBusy(false);
    }
  };

  const handleClearIdleEvents = async () => {
    setIdleBusy(true);
    try {
      setIdleState(await clearIdleAutosaveEvents());
    } catch {
      // ignore
    } finally {
      setIdleBusy(false);
    }
  };
  const guardCfg = snapshot?.guard_config ?? {
    schema_version: 1,
    enabled: true,
    interval_minutes: 5,
    only_saved_documents: true,
  };
  const heartbeat = snapshot?.plugin_heartbeat ?? null;

  const allDocs = snapshot?.documents ?? [];
  const attentionDocs = allDocs.filter(
    (doc) => !doc.disk_exists || doc.status === "requested" || doc.status === "unconfirmed"
  );
  const docs =
    filter === "attention"
      ? attentionDocs
      : filter === "verified"
        ? allDocs.filter((doc) => doc.reopen_verified)
        : allDocs;

  const summary = snapshot?.summary ?? {
    total: 0,
    updated: 0,
    unconfirmed: 0,
    requested: 0,
    seen: 0,
    reopen_verified: 0,
  };

  return (
    <div className="space-y-5" aria-busy={loading}>
      {/* Native Illustrator Autosave Guard Policy */}
      {platform === "macos" && (
        <section className="space-y-2">
          <div className="flex items-center justify-between px-2">
            <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
              Illustrator 原生自动保存守护
            </h2>
            <span className="tabular-nums text-[11.5px] text-[var(--ink-muted)]">
              {heartbeat && heartbeat.last_tick_ts > 0
                ? `上次宿主心跳 ${formatUnixTime(heartbeat.last_tick_ts)} · 累计 ${heartbeat.save_count} 次`
                : "等待 Illustrator 插件心跳"}
            </span>
          </div>
          <div className="apple-group">
            <div className="apple-row justify-between gap-4">
              <div className="flex items-center gap-3">
                <AppleIconBadge icon={ShieldCheck} tone="green" size="md" />
                <div>
                  <p className="text-[13px] font-medium text-[var(--ink-primary)]">
                    开启定时静默保存
                  </p>
                  <p className="text-[11.5px] text-[var(--ink-secondary)]">
                    仅对已落盘且有修改的文档生效，不弹窗打断未命名草稿
                  </p>
                </div>
              </div>
              <AppleSwitch
                checked={guardCfg.enabled}
                disabled={loading || !snapshot}
                onChange={(next) =>
                  onSaveGuardConfig(
                    next,
                    guardCfg.interval_minutes,
                    guardCfg.only_saved_documents
                  )
                }
                ariaLabel="开启 Illustrator 原生自动保存守护"
              />
            </div>

            <div className="apple-row justify-between gap-4">
              <span className="flex items-center gap-3">
                <AppleIconBadge icon={Clock} tone="blue" size="md" />
                <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                  自动保存周期
                </span>
              </span>
              <SegmentedTabs
                id="autosave-interval-select"
                size="sm"
                disabled={loading || !snapshot}
                value={String(guardCfg.interval_minutes)}
                onChange={(v) =>
                  onSaveGuardConfig(
                    guardCfg.enabled,
                    Number(v),
                    guardCfg.only_saved_documents
                  )
                }
                options={[
                  { id: "3", label: "3 分钟" },
                  { id: "5", label: "5 分钟" },
                  { id: "10", label: "10 分钟" },
                  { id: "15", label: "15 分钟" },
                ]}
              />
            </div>
          </div>
        </section>
      )}
      {/* Cross-Platform Native Idle Autosave Guard (macOS & Windows) */}
      {idleState && (
        <section className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2 px-2">
            <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
              闲时无感自动保存守护（全软件通用 · {platform === "windows" ? "Windows Win32 原生" : "macOS 原生"}）
            </h2>
            <span className="tabular-nums text-[11.5px] text-[var(--ink-muted)]">
              {idleState.worker_running
                ? `监测中 · 空闲 ${idleState.current_idle_secs.toFixed(1)}s · 已发保存 ${idleState.total_saves_sent} 次`
                : "守护已暂停（0 后台占用）"}
            </span>
          </div>

          <div className="apple-group">
            <div className="apple-row justify-between gap-4">
              <div className="flex items-center gap-3">
                <AppleIconBadge
                  icon={Activity}
                  tone={idleState.config.master_enabled ? "green" : "blue"}
                  size="md"
                />
                <div>
                  <p className="text-[13px] font-medium text-[var(--ink-primary)]">
                    停笔即存 · 闲时自动保存守护
                  </p>
                  <p className="text-[11.5px] text-[var(--ink-secondary)]">
                    绘图与拖拽时静默避让绝不卡顿；检测到键鼠停顿且前台为目标创作软件时自动落盘，单次空闲仅触发一次。
                  </p>
                </div>
              </div>
              <AppleSwitch
                checked={idleState.config.master_enabled}
                disabled={idleBusy}
                onChange={(next) =>
                  void handleSaveIdleMaster(next, idleState.config.global_mode)
                }
                ariaLabel="开启闲时自动保存守护"
              />
            </div>

            <div className="apple-row flex-wrap justify-between gap-3">
              <span className="flex items-center gap-3">
                <AppleIconBadge icon={ShieldCheck} tone="teal" size="md" />
                <div>
                  <p className="text-[13px] font-medium text-[var(--ink-primary)]">
                    全局安全策略
                  </p>
                  <p className="text-[11px] text-[var(--ink-muted)]">
                    {idleState.config.global_mode === "observe"
                      ? "仅观察模式：只记录触发时机，不发送保存快捷键（首次启用推荐）"
                      : idleState.config.global_mode === "notify"
                        ? "仅提醒模式：空闲达标时记录提醒，适合录音与视频渲染软件"
                        : `自动保存模式：空闲达标且无弹窗/未命名草稿时静默发送 ${platform === "windows" ? "Ctrl+S" : "⌘S"}`}
                  </p>
                </div>
              </span>
              <SegmentedTabs
                id="idle-global-mode"
                size="sm"
                disabled={idleBusy}
                value={idleState.config.global_mode}
                onChange={(v) =>
                  void handleSaveIdleMaster(
                    idleState.config.master_enabled,
                    v as IdleGuardMode
                  )
                }
                options={[
                  { id: "observe", label: "仅观察" },
                  { id: "notify", label: "仅提醒" },
                  { id: "autosave", label: "自动保存" },
                ]}
              />
            </div>

            {platform === "macos" &&
              idleState.config.global_mode === "autosave" &&
              !idleState.accessibility_trusted && (
                <div className="apple-row gap-2.5 bg-[var(--apple-orange-soft)] text-[11.5px] text-[var(--apple-orange)]">
                  <AlertTriangle className="h-4 w-4 shrink-0" />
                  <span>
                    macOS 发送 ⌘S 需先在「系统设置 → 隐私与安全性 → 辅助功能」勾选创作工具箱 v2；未授权前系统会自动安全跳过。
                  </span>
                </div>
              )}

            {idleMsg && (
              <div className="apple-row gap-2 text-[11.5px] text-[var(--apple-red)]">
                <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                <span>{idleMsg}</span>
              </div>
            )}

            {/* App Rules List */}
            <div className="border-t border-[var(--divider)] px-4 py-3 space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-[11.5px] font-semibold text-[var(--ink-secondary)]">
                  守护软件规则（{idleState.config.rules.filter((r) => r.enabled).length} /{" "}
                  {idleState.config.rules.length} 已启用）
                </span>
                <button
                  type="button"
                  onClick={() => setShowAddRule((v) => !v)}
                  className="inline-flex items-center gap-1 text-[11.5px] font-medium text-[var(--apple-blue-ink)] hover:underline"
                >
                  <Plus className="h-3.5 w-3.5" />
                  <span>{showAddRule ? "收起表单" : "添加软件规则"}</span>
                </button>
              </div>

              {showAddRule && (
                <div className="grid grid-cols-1 gap-2 rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-canvas)] p-3 sm:grid-cols-4">
                  <input
                    type="text"
                    value={customAppName}
                    onChange={(e) => setCustomAppName(e.target.value)}
                    placeholder="软件名，如 Figma"
                    className="apple-input h-8 px-2.5 text-[12px]"
                  />
                  <input
                    type="text"
                    value={customPattern}
                    onChange={(e) => setCustomPattern(e.target.value)}
                    placeholder="进程/包名关键词（可选）"
                    className="apple-input h-8 px-2.5 text-[12px]"
                  />
                  <div className="flex items-center gap-1.5">
                    <input
                      type="number"
                      min={1}
                      max={60}
                      value={customIntervalMins}
                      onChange={(e) => setCustomIntervalMins(e.target.value)}
                      className="apple-input h-8 w-16 px-2 text-[12px]"
                      title="最短保存间隔（分钟）"
                    />
                    <span className="text-[11px] text-[var(--ink-muted)]">分 / 空闲</span>
                    <input
                      type="number"
                      min={2}
                      max={60}
                      value={customIdleSecs}
                      onChange={(e) => setCustomIdleSecs(e.target.value)}
                      className="apple-input h-8 w-14 px-2 text-[12px]"
                      title="空闲秒数"
                    />
                    <span className="text-[11px] text-[var(--ink-muted)]">秒</span>
                  </div>
                  <button
                    type="button"
                    disabled={idleBusy || !customAppName.trim()}
                    onClick={() => void handleAddCustomRule()}
                    className="apple-btn apple-btn-primary h-8 px-3 text-[12px]"
                  >
                    添加并启用
                  </button>
                </div>
              )}

              <div className="divide-y divide-[var(--divider)] rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-canvas)]">
                {idleState.config.rules.map((rule) => (
                  <div
                    key={rule.id}
                    className="flex flex-wrap items-center justify-between gap-2 px-3 py-2"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-[12.5px] font-medium text-[var(--ink-primary)]">
                          {rule.app_name}
                        </span>
                        <span className="rounded-full bg-[var(--bg-pill-search)] px-2 py-0.5 text-[10px] text-[var(--ink-secondary)]">
                          {rule.mode === "autosave"
                            ? "自动保存"
                            : rule.mode === "notify"
                              ? "仅提醒"
                              : "仅观察"}
                        </span>
                        {rule.skip_when_aip_active && platform === "macos" && (
                          <span className="rounded-full bg-[var(--apple-blue-soft)] px-2 py-0.5 text-[10px] text-[var(--apple-blue-ink)]">
                            .aip 活跃时自动避让
                          </span>
                        )}
                      </div>
                      <p className="tabular-nums text-[11px] text-[var(--ink-muted)]">
                        最短间隔 {Math.round(rule.min_interval_secs / 60)} 分钟 · 停笔{" "}
                        {rule.idle_threshold_secs} 秒触发 · 匹配：{rule.match_patterns.join(" / ")}
                      </p>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      <select
                        aria-label={`${rule.app_name} 模式`}
                        disabled={idleBusy}
                        value={rule.mode}
                        onChange={(e) =>
                          void handleUpdateIdleRule({
                            ...rule,
                            mode: e.target.value as IdleGuardMode,
                          })
                        }
                        className="rounded-[8px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2 py-1 text-[11px] text-[var(--ink-primary)]"
                      >
                        <option value="autosave">自动保存</option>
                        <option value="notify">仅提醒</option>
                        <option value="observe">仅观察</option>
                      </select>
                      <AppleSwitch
                        checked={rule.enabled}
                        disabled={idleBusy}
                        onChange={(next) =>
                          void handleUpdateIdleRule({ ...rule, enabled: next })
                        }
                        ariaLabel={`启用 ${rule.app_name} 闲时自动保存`}
                      />
                      <button
                        type="button"
                        disabled={idleBusy}
                        onClick={() => void handleDeleteIdleRule(rule.id)}
                        title="删除规则"
                        className="rounded-md p-1 text-[var(--ink-muted)] hover:bg-[var(--bg-row-hover)] hover:text-[var(--apple-red)]"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            {idleState.events.length > 0 && (
              <div className="border-t border-[var(--divider)] px-4 py-2.5 space-y-1.5">
                <div className="flex items-center justify-between">
                  <span className="text-[11px] font-semibold text-[var(--ink-secondary)]">
                    最近闲时触发记录（{idleState.events.length}）
                  </span>
                  <button
                    type="button"
                    onClick={() => void handleClearIdleEvents()}
                    className="text-[11px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                  >
                    清空记录
                  </button>
                </div>
                <div className="max-h-36 space-y-1 overflow-y-auto">
                  {idleState.events.slice(0, 8).map((ev, idx) => (
                    <div
                      key={`${ev.timestamp}-${idx}`}
                      className="flex items-center justify-between gap-2 rounded-[8px] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-[11px]"
                    >
                      <span className="min-w-0 truncate text-[var(--ink-primary)]">
                        {ev.message}
                      </span>
                      <span className="shrink-0 tabular-nums font-mono text-[10px] text-[var(--ink-muted)]">
                        {new Date(ev.timestamp).toLocaleTimeString("zh-CN", {
                          hour: "2-digit",
                          minute: "2-digit",
                          second: "2-digit",
                        })}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </section>
      )}

      {/* Top Action & Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedTabs
          id="autosave-filter"
          size="sm"
          value={filter}
          onChange={(v) => setFilter(v as FilterMode)}
          options={[
            { id: "all", label: `全部 (${summary.total})` },
            {
              id: "attention",
              label: `待确认 (${attentionDocs.length})`,
            },
            {
              id: "verified",
              label: `已核验 (${summary.reopen_verified})`,
            },
          ]}
        />

        <button
          type="button"
          onClick={onRefresh}
          disabled={loading}
          className="apple-btn apple-btn-secondary h-[30px] px-3 text-[12px]"
        >
          <RefreshCw
            className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`}
            strokeWidth={1.8}
          />
          <span>刷新状态</span>
        </button>
      </div>

      {/* Summary Metric Strip */}
      <section className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <div className="apple-group-padded p-3.5">
          <div className="flex items-center justify-between">
            <span className="text-[11.5px] text-[var(--ink-secondary)]">跟踪文档</span>
            <AppleIconBadge icon={HardDrive} tone="blue" size="sm" />
          </div>
          <p className="tabular-nums mt-2 text-[22px] font-semibold tracking-tight text-[var(--ink-primary)]">
            {summary.total}
          </p>
        </div>

        <div className="apple-group-padded p-3.5">
          <div className="flex items-center justify-between">
            <span className="text-[11.5px] text-[var(--ink-secondary)]">磁盘已更新</span>
            <AppleIconBadge icon={FileCheck2} tone="teal" size="sm" />
          </div>
          <p className="tabular-nums mt-2 text-[22px] font-semibold tracking-tight text-[var(--ink-primary)]">
            {summary.updated}
          </p>
        </div>

        <div className="apple-group-padded p-3.5">
          <div className="flex items-center justify-between">
            <span className="text-[11.5px] text-[var(--ink-secondary)]">写入待确认</span>
            <AppleIconBadge icon={Clock} tone="orange" size="sm" />
          </div>
          <p className="tabular-nums mt-2 text-[22px] font-semibold tracking-tight text-[var(--ink-primary)]">
            {summary.unconfirmed}
          </p>
        </div>

        <div className="apple-group-padded p-3.5">
          <div className="flex items-center justify-between">
            <span className="text-[11.5px] text-[var(--ink-secondary)]">重开已核验</span>
            <AppleIconBadge icon={ShieldCheck} tone="green" size="sm" />
          </div>
          <p className="tabular-nums mt-2 text-[22px] font-semibold tracking-tight text-[var(--ink-primary)]">
            {summary.reopen_verified}
          </p>
        </div>
      </section>

      {snapshot?.warning && (
        <div
          role="alert"
          className="flex items-center gap-2.5 rounded-[12px] border border-[var(--apple-orange-border)] bg-[var(--apple-orange-soft)] px-4 py-3 text-[12.5px] text-[var(--apple-orange)]"
        >
          <AlertTriangle className="h-4 w-4 shrink-0" strokeWidth={1.8} />
          <span>{snapshot.warning}</span>
        </div>
      )}

      {/* Tracked Document Evidence List */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            文档写入与重开核验记录
          </h2>
          {snapshot && (
            <span
              title={snapshot.index_path}
              className="max-w-[340px] truncate font-mono text-[11px] text-[var(--ink-muted)]"
            >
              {snapshot.index_path}
            </span>
          )}
        </div>

        <div className="apple-group">
          {!snapshot ? (
            <div className="apple-row justify-center py-8 text-[13px] text-[var(--ink-muted)]">
              {loading ? "正在读取保存历史…" : "请刷新以读取保存历史"}
            </div>
          ) : !snapshot.index_exists && !snapshot.warning ? (
            <div className="apple-row flex-col items-center justify-center gap-2 py-10 text-center">
              <AppleIconBadge icon={ShieldCheck} tone="green" size="lg" />
              <p className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                未检测到 Autosave Lite 历史索引
              </p>
              <p className="max-w-[420px] font-mono text-[11.5px] text-[var(--ink-muted)]">
                {snapshot.index_path}
              </p>
            </div>
          ) : docs.length === 0 ? (
            <div className="apple-row justify-center py-8 text-[13px] text-[var(--ink-muted)]">
              当前筛选条件下无记录
            </div>
          ) : (
            docs.map((doc) => {
              const badge = evidenceBadge(doc);
              const canVerify =
                doc.status === "updated" && doc.disk_exists && doc.disk_modified_at != null;
              return (
                <div
                  key={doc.path}
                  className="apple-row flex-wrap items-center justify-between gap-3 py-3"
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="truncate text-[13.5px] font-medium text-[var(--ink-primary)]">
                        {doc.file_name}
                      </span>
                      <span className="rounded-full bg-[var(--bg-pill-search)] px-2 py-0.5 text-[11px] text-[var(--ink-secondary)]">
                        {doc.host_app}
                      </span>
                      <span
                        className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${badge.className}`}
                      >
                        {badge.label}
                      </span>
                    </div>

                    <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 font-mono text-[11px] text-[var(--ink-muted)]">
                      <span className="max-w-[360px] truncate" title={doc.path}>
                        {doc.path}
                      </span>
                      <span>
                        {doc.disk_exists
                          ? formatFileSize(doc.disk_size_bytes)
                          : "磁盘缺失"}
                      </span>
                      <span>
                        更新 {formatUnixTime(doc.disk_modified_at ?? doc.file_modified_at)}
                      </span>
                    </div>
                  </div>

                  {(doc.reopen_verified || canVerify) && (
                    <button
                      type="button"
                      disabled={loading}
                      onClick={() => onToggleVerify(doc, !doc.reopen_verified)}
                      className={`apple-btn h-7 shrink-0 px-3 text-[12px] ${
                        doc.reopen_verified
                          ? "apple-btn-secondary"
                          : "apple-btn-primary"
                      }`}
                    >
                      <CheckCircle2 className="h-3.5 w-3.5" strokeWidth={1.9} />
                      <span>{doc.reopen_verified ? "撤销核验" : "标记已核验"}</span>
                    </button>
                  )}
                </div>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
}
