import { listen } from "@tauri-apps/api/event";
import {
  Check,
  CheckCircle2,
  ChevronsUpDown,
  Copy,
  FolderOpen,
  Play,
  Plus,
  RotateCcw,
  Save,
  Square,
  Terminal,
  Trash2,
  X,
  XCircle,
  ZoomIn,
} from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { PermissionBadges } from "../components/PermissionBadges";
import { SchemaForm } from "../components/SchemaForm";
import { SegmentedTabs } from "../components/SegmentedTabs";
import {
  cancelPluginTask,
  openPathInOs,
  pickFilesDialog,
  runPluginAction,
  savePluginConfig,
} from "../lib/tauri";
import type { PluginRecord, PluginRegistry, PluginRunReport } from "../types/plugin";

interface PluginRunnerPageProps {
  plugins: PluginRecord[];
  selectedPluginId: string | null;
  onSelectPlugin: (pluginId: string) => void;
  inputFiles: string[];
  onSetInputFiles: (files: string[]) => void;
  onRegistryUpdated: (registry: PluginRegistry) => void;
  onTaskStateChange?: (state: { running: boolean; progress: string }) => void;
  onNotify: (message: string) => void;
}

type SvgBackdrop = "checker" | "light" | "dark";
type SvgZoom = "fit" | "100" | "150";

const SVG_BACKDROP_OPTIONS = [
  { id: "checker", label: "棋盘" },
  { id: "light", label: "浅色" },
  { id: "dark", label: "深色" },
];

export function PluginRunnerPage({
  plugins,
  selectedPluginId,
  onSelectPlugin,
  inputFiles,
  onSetInputFiles,
  onRegistryUpdated,
  onTaskStateChange,
  onNotify,
}: PluginRunnerPageProps) {
  const current =
    plugins.find((p) => p.manifest.id === selectedPluginId) ?? plugins[0] ?? null;

  const [draftConfig, setDraftConfig] = useState<Record<string, unknown>>({});
  const [saving, setSaving] = useState(false);
  const [running, setRunning] = useState(false);
  const [taskId, setTaskId] = useState<string | null>(null);
  const [progressCounts, setProgressCounts] = useState<{
    completed: number;
    total: number;
  } | null>(null);
  const [lastLog, setLastLog] = useState("");
  const [cancelling, setCancelling] = useState(false);
  const [report, setReport] = useState<PluginRunReport | null>(null);
  const [runError, setRunError] = useState<string | null>(null);

  const [svgBackdrop, setSvgBackdrop] = useState<SvgBackdrop>("checker");
  const [svgZoom, setSvgZoom] = useState<SvgZoom>("fit");
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  useEffect(() => {
    if (current) {
      setDraftConfig({ ...current.config });
      setReport(null);
      setRunError(null);
    }
  }, [current?.manifest.id]);

  useEffect(() => {
    const label = progressCounts
      ? `${progressCounts.completed}/${progressCounts.total}`
      : "";
    onTaskStateChange?.({ running, progress: label });
  }, [running, progressCounts, onTaskStateChange]);

  if (!current) {
    return (
      <div className="apple-group">
        <div className="apple-row justify-center py-12 text-[13px] text-[var(--ink-muted)]">
          暂无可用插件
        </div>
      </div>
    );
  }

  const { manifest } = current;
  const isRunnableCli = manifest.kind === "cli-tool";
  const progressPercent =
    progressCounts && progressCounts.total > 0
      ? Math.min(
          100,
          Math.round((progressCounts.completed / progressCounts.total) * 100)
        )
      : 0;

  const handleCopyText = async (key: string, text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      onNotify(`已复制${label}`);
      window.setTimeout(() => {
        setCopiedKey((prev) => (prev === key ? null : prev));
      }, 1600);
    } catch {
      onNotify("复制失败");
    }
  };

  const handleAddFiles = async () => {
    try {
      const files = await pickFilesDialog(
        manifest.accepted_extensions.length > 0
          ? manifest.accepted_extensions
          : undefined
      );
      if (files.length > 0) {
        onSetInputFiles(Array.from(new Set([...inputFiles, ...files])));
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "选择文件失败");
    }
  };

  const handleSaveConfig = async () => {
    setSaving(true);
    try {
      const updated = await savePluginConfig(manifest.id, draftConfig);
      onRegistryUpdated(updated);
      onNotify("配置已保存");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "保存失败");
    } finally {
      setSaving(false);
    }
  };

  const handleResetDefaults = () => {
    const defaults: Record<string, unknown> = {};
    for (const field of manifest.config_schema) {
      if (field.default !== undefined) {
        defaults[field.key] = field.default;
      }
    }
    setDraftConfig(defaults);
    onNotify("已恢复默认参数");
  };

  const handleRun = async () => {
    if (!isRunnableCli) return;
    setRunning(true);
    setRunError(null);
    setReport(null);
    setProgressCounts({
      completed: 0,
      total: Math.max(inputFiles.length, 1),
    });
    setLastLog("");
    setCancelling(false);
    const id = crypto.randomUUID();
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listen<{
        task_id: string;
        completed: number;
        total: number;
        stdout: string;
        stderr: string;
      }>("plugin-task-progress", ({ payload }) => {
        if (payload.task_id !== id) return;
        setProgressCounts({
          completed: payload.completed,
          total: payload.total,
        });
        const chunk = (payload.stderr || payload.stdout).trim();
        if (chunk) setLastLog(chunk.slice(-600));
      });
      setTaskId(id);
      const res = await runPluginAction(manifest.id, inputFiles, draftConfig, id);
      setReport(res);
      onNotify(
        `${res.cancelled ? "已取消" : "已完成"} · ${res.succeeded}/${res.total}`
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setRunError(msg);
      onNotify(msg);
    } finally {
      unlisten?.();
      setTaskId(null);
      setRunning(false);
      setProgressCounts(null);
    }
  };

  const handleCancel = async () => {
    if (!taskId) return;
    setCancelling(true);
    try {
      await cancelPluginTask(taskId);
    } catch (err) {
      setCancelling(false);
      onNotify(err instanceof Error ? err.message : String(err));
    }
  };

  const handleOpenParent = async (filePath: string) => {
    const idx = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
    const dir =
      idx === 0 || /^[A-Za-z]:[/\\]$/.test(filePath.slice(0, idx + 1))
        ? filePath.slice(0, idx + 1)
        : filePath.slice(0, idx);
    try {
      await openPathInOs(dir);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "无法打开目录");
    }
  };

  return (
    <div className="space-y-5">
      {/* Top Plugin Selector & Execution Group */}
      <div className="apple-group">
        <div className="apple-row">
          <span className="text-[13.5px] font-medium text-[var(--ink-primary)]">
            当前插件
          </span>
          <div className="flex items-center gap-2.5">
            <div className="apple-inline-select-wrap">
              <select
                disabled={running}
                aria-label="切换插件"
                value={manifest.id}
                onChange={(e) => onSelectPlugin(e.target.value)}
                className="apple-inline-select font-medium text-[var(--ink-primary)]"
              >
                {plugins.map((p) => (
                  <option key={p.manifest.id} value={p.manifest.id}>
                    {p.manifest.name}
                    {p.enabled ? "" : "（已禁用）"}
                  </option>
                ))}
              </select>
              <ChevronsUpDown
                className="pointer-events-none absolute right-1.5 h-3.5 w-3.5 text-[var(--ink-muted)]"
                strokeWidth={2}
              />
            </div>

            {taskId && (
              <button
                type="button"
                disabled={cancelling}
                onClick={() => void handleCancel()}
                className="apple-btn apple-btn-danger h-8 px-3.5 text-[12px]"
              >
                <Square className="h-3 w-3 fill-current" />
                <span>{cancelling ? "取消中…" : "取消"}</span>
              </button>
            )}

            {isRunnableCli && (
              <button
                type="button"
                disabled={
                  running ||
                  !current.enabled ||
                  (manifest.action?.type === "cli" &&
                    manifest.action.input_mode !== "none" &&
                    inputFiles.length === 0)
                }
                onClick={handleRun}
                className="apple-btn apple-btn-primary h-8 px-4 text-[12.5px]"
              >
                <Play className="h-3 w-3 fill-current" />
                <span className="tabular-nums">
                  {running
                    ? `${
                        progressCounts
                          ? `${progressCounts.completed}/${progressCounts.total}`
                          : "执行中"
                      }`
                    : "执行"}
                </span>
              </button>
            )}
          </div>
        </div>
      </div>

      {!current.enabled && (
        <div className="rounded-[12px] border border-[var(--apple-red-border)] bg-[var(--apple-red-soft)] px-4 py-2.5 text-[12.5px] text-[var(--apple-red)]">
          当前插件已禁用，请在「插件管理」中启用。
        </div>
      )}

      {runError && (
        <div className="rounded-[12px] border border-[var(--apple-red-border)] bg-[var(--apple-red-soft)] px-4 py-2.5 text-[12.5px] text-[var(--apple-red)]">
          {runError}
        </div>
      )}

      {/* Parameters Group */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            参数
          </h2>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={handleResetDefaults}
              className="apple-btn apple-btn-ghost h-6 px-2 text-[11.5px]"
            >
              <RotateCcw className="h-3 w-3" strokeWidth={1.8} />
              <span>重置</span>
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={handleSaveConfig}
              className="apple-btn apple-btn-secondary h-6 px-2.5 text-[11.5px]"
            >
              <Save className="h-3 w-3" strokeWidth={1.8} />
              <span>{saving ? "保存中…" : "保存"}</span>
            </button>
          </div>
        </div>

        <div className="apple-group">
          <SchemaForm
            fields={manifest.config_schema}
            values={draftConfig}
            onChange={setDraftConfig}
            disabled={running}
          />
          {manifest.permissions.length > 0 && (
            <div className="apple-row">
              <span className="text-[12.5px] text-[var(--ink-secondary)]">权限</span>
              <PermissionBadges permissions={manifest.permissions} />
            </div>
          )}
        </div>
      </section>

      {/* File Queue Group */}
      {isRunnableCli && (
        <section className="space-y-2">
          <div className="flex items-center justify-between px-2">
            <h2 className="tabular-nums text-[12px] font-semibold text-[var(--ink-secondary)]">
              文件队列（{inputFiles.length}）
            </h2>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={running}
                onClick={handleAddFiles}
                className="apple-btn apple-btn-secondary h-6 px-2.5 text-[11.5px]"
              >
                <Plus className="h-3 w-3" strokeWidth={2} />
                <span>添加</span>
              </button>
              {inputFiles.length > 0 && (
                <button
                  type="button"
                  disabled={running}
                  onClick={() => onSetInputFiles([])}
                  className="apple-btn apple-btn-ghost h-6 px-2 text-[11.5px] text-[var(--apple-red)] hover:bg-[var(--apple-red-soft)] hover:text-[var(--apple-red)]"
                >
                  <Trash2 className="h-3 w-3" strokeWidth={1.8} />
                </button>
              )}
            </div>
          </div>

          <div className="apple-group">
            {inputFiles.length === 0 ? (
              <div className="apple-row justify-center py-6 text-[12.5px] text-[var(--ink-muted)]">
                拖入文件或点击添加
              </div>
            ) : (
              inputFiles.map((file) => {
                const name = file.split(/[/\\]/).pop() ?? file;
                return (
                  <div key={file} className="apple-row py-2.5">
                    <span
                      title={file}
                      className="min-w-0 truncate font-mono text-[12px] text-[var(--ink-primary)]"
                    >
                      {name}
                    </span>
                    <button
                      type="button"
                      disabled={running}
                      aria-label={`移除 ${name}`}
                      onClick={() =>
                        onSetInputFiles(inputFiles.filter((f) => f !== file))
                      }
                      className="shrink-0 text-[var(--ink-muted)] transition-colors hover:text-[var(--apple-red)] disabled:opacity-30"
                    >
                      <X className="h-3.5 w-3.5" strokeWidth={1.8} />
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </section>
      )}

      {/* Live Progress */}
      {running && (
        <section className="apple-group-padded space-y-3 p-4">
          <div className="flex items-center justify-between text-[12.5px]">
            <span className="font-medium text-[var(--ink-primary)]">处理进度</span>
            <span className="tabular-nums font-mono text-[12px] text-[var(--ink-secondary)]">
              {progressCounts
                ? `${progressCounts.completed} / ${progressCounts.total} · ${progressPercent}%`
                : "准备中"}
            </span>
          </div>

          <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-switch-off)]">
            <motion.div
              initial={{ width: "6%" }}
              animate={{ width: `${Math.max(progressPercent, 8)}%` }}
              transition={{ duration: 0.35, ease: "easeOut" }}
              className="relative h-full overflow-hidden rounded-full bg-[var(--apple-blue)]"
            >
              <motion.div
                initial={{ x: "-100%" }}
                animate={{ x: "200%" }}
                transition={{
                  duration: 1.5,
                  repeat: Infinity,
                  ease: "linear",
                }}
                className="absolute inset-y-0 w-1/2 bg-gradient-to-r from-transparent via-white/45 to-transparent"
              />
            </motion.div>
          </div>

          {lastLog && (
            <div className="flex items-start gap-2 rounded-[10px] bg-[var(--bg-code)] px-3 py-2 font-mono text-[11px] text-[var(--ink-code)]">
              <Terminal
                className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--ink-code-muted)]"
                strokeWidth={1.8}
              />
              <span className="break-all">{lastLog}</span>
            </div>
          )}
        </section>
      )}

      {/* Output Results */}
      {report && (
        <section className="space-y-3">
          <div className="flex items-center justify-between px-2 text-[12px]">
            <span className="tabular-nums font-semibold text-[var(--ink-secondary)]">
              输出 · {report.succeeded}/{report.total}
              {report.failed > 0 ? ` · 失败 ${report.failed}` : ""}
            </span>
            <span className="tabular-nums font-mono text-[11.5px] text-[var(--ink-muted)]">
              {report.total_duration_ms} ms
            </span>
          </div>

          <div className="space-y-3">
            {report.items.map((item, idx) => {
              const itemKey = `${item.input_path ?? idx}-${idx}`;
              return (
                <div key={itemKey} className="apple-group-padded space-y-3 p-4">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-2">
                      {item.success ? (
                        <CheckCircle2
                          className="h-4 w-4 shrink-0 text-[var(--apple-green)]"
                          strokeWidth={2}
                        />
                      ) : (
                        <XCircle
                          className="h-4 w-4 shrink-0 text-[var(--apple-red)]"
                          strokeWidth={2}
                        />
                      )}
                      <span className="truncate font-mono text-[12px] font-medium text-[var(--ink-primary)]">
                        {item.input_path?.split(/[/\\]/).pop() ?? `#${idx + 1}`}
                      </span>
                    </div>

                    <div className="flex shrink-0 items-center gap-2">
                      <span className="tabular-nums font-mono text-[11px] text-[var(--ink-muted)]">
                        {item.duration_ms} ms
                      </span>
                      {item.output_path && (
                        <button
                          type="button"
                          onClick={() => handleOpenParent(item.output_path!)}
                          className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                        >
                          <FolderOpen className="h-3 w-3" strokeWidth={1.8} />
                          <span>目录</span>
                        </button>
                      )}
                    </div>
                  </div>

                  {item.stdout && (
                    <p className="rounded-[9px] bg-[var(--bg-group-elevated)] px-3 py-2 font-mono text-[11px] text-[var(--ink-secondary)]">
                      {item.stdout}
                    </p>
                  )}
                  {item.stderr && (
                    <p className="rounded-[9px] bg-[var(--apple-red-soft)] px-3 py-2 font-mono text-[11px] text-[var(--apple-red)]">
                      {item.stderr}
                    </p>
                  )}

                  {item.preview_kind === "svg" && item.preview_content && (
                    <div className="space-y-2.5">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <SegmentedTabs
                          id={`apple-svg-bg-${itemKey}`}
                          options={SVG_BACKDROP_OPTIONS}
                          value={svgBackdrop}
                          onChange={(v) => setSvgBackdrop(v as SvgBackdrop)}
                          size="sm"
                        />

                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() =>
                              setSvgZoom((prev) =>
                                prev === "fit"
                                  ? "100"
                                  : prev === "100"
                                  ? "150"
                                  : "fit"
                              )
                            }
                            className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11px]"
                          >
                            <ZoomIn className="h-3 w-3" strokeWidth={1.8} />
                            <span className="tabular-nums">
                              {svgZoom === "fit" ? "适应" : `${svgZoom}%`}
                            </span>
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              void handleCopyText(
                                `svg-${itemKey}`,
                                item.preview_content!,
                                " SVG"
                              )
                            }
                            className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11px]"
                          >
                            {copiedKey === `svg-${itemKey}` ? (
                              <Check
                                className="h-3 w-3 text-[var(--apple-green)]"
                                strokeWidth={2.2}
                              />
                            ) : (
                              <Copy className="h-3 w-3" strokeWidth={1.8} />
                            )}
                            <span>复制</span>
                          </button>
                        </div>
                      </div>

                      <div
                        className={`flex max-h-[280px] min-h-[160px] items-center justify-center overflow-auto rounded-[11px] border border-[var(--border-group)] p-5 ${
                          svgBackdrop === "checker"
                            ? "apple-checkerboard"
                            : svgBackdrop === "light"
                            ? "bg-white"
                            : "bg-[#1c1c1e]"
                        }`}
                      >
                        <img
                          alt="SVG 预览"
                          src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(
                            item.preview_content
                          )}`}
                          className={
                            svgZoom === "fit"
                              ? "max-h-[230px] max-w-full object-contain"
                              : svgZoom === "100"
                              ? "max-w-none scale-100"
                              : "max-w-none scale-150"
                          }
                        />
                      </div>
                    </div>
                  )}

                  {item.preview_kind === "json" && item.preview_content && (
                    <div className="space-y-1.5">
                      <div className="flex justify-end">
                        <button
                          type="button"
                          onClick={() =>
                            void handleCopyText(
                              `json-${itemKey}`,
                              item.preview_content!,
                              " JSON"
                            )
                          }
                          className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11px]"
                        >
                          {copiedKey === `json-${itemKey}` ? (
                            <Check
                              className="h-3 w-3 text-[var(--apple-green)]"
                              strokeWidth={2.2}
                            />
                          ) : (
                            <Copy className="h-3 w-3" strokeWidth={1.8} />
                          )}
                          <span>复制 JSON</span>
                        </button>
                      </div>
                      <pre className="max-h-[260px] overflow-auto rounded-[11px] bg-[var(--bg-code)] p-3.5 font-mono text-[11px] leading-relaxed text-[var(--ink-code)]">
                        {item.preview_content}
                      </pre>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}
