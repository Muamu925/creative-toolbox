import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  FileCheck2,
  HardDrive,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import { AppleSwitch } from "../../components/AppleSwitch";
import { SegmentedTabs } from "../../components/SegmentedTabs";
import type { AutosaveDocumentView, AutosaveSnapshot } from "../../lib/autosave";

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
      {platform === "windows" && (
        <div className="apple-group-padded flex items-center gap-3 p-4">
          <AppleIconBadge icon={ShieldCheck} tone="green" size="md" />
          <div>
            <h2 className="text-[13px] font-medium text-[var(--ink-primary)]">Windows 自动保存</h2>
            <p className="text-[12px] text-[var(--ink-secondary)]">
              请在独立的 Autosave Lite 中设置保存规则。这里显示兼容的保存历史和重开核验记录。
            </p>
          </div>
        </div>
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
