import {
  AlertTriangle,
  ArrowUpCircle,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  CloudDownload,
  Copy,
  Globe,
  HardDriveDownload,
  Link2,
  RefreshCw,
  RotateCcw,
  Server,
  ShieldCheck,
  SlidersHorizontal,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import { AppleSwitch } from "../../components/AppleSwitch";
import { SegmentedTabs } from "../../components/SegmentedTabs";
import { installAipPlugin } from "../../lib/fonts";
import {
  applyAppUpdateAndRestart,
  cancelAppUpdateDownload,
  checkAipSyncStatus,
  downloadAppUpdate,
  listenUpdaterProgress,
  saveUpdaterConfig,
  skipUpdateVersion,
  type StagedUpdatePackage,
  type UpdateChannel,
  type UpdateCheckReport,
  type UpdateDownloadProgress,
  type UpdatePackageKind,
  type UpdaterStateView,
  type UpdateSourceMode,
} from "../../lib/updater";

interface SoftwareUpdateViewProps {
  updaterState: UpdaterStateView | null;
  report: UpdateCheckReport | null;
  checking: boolean;
  onCheckNow: (force?: boolean, probeAll?: boolean) => Promise<void>;
  onUpdaterStateChanged: (next: UpdaterStateView) => void;
  onNotify: (msg: string) => void;
}

function formatBytes(bytes?: number | null): string {
  if (bytes == null || bytes <= 0) return "--";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatSpeed(bps: number): string {
  if (bps <= 0) return "";
  if (bps < 1024 * 1024) return `${(bps / 1024).toFixed(0)} KB/s`;
  return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`;
}

function formatShortTime(iso?: string | null): string {
  if (!iso) return "尚未检查";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function formatPackageKind(kind?: UpdatePackageKind | null): string | null {
  switch (kind) {
    case "app_tar_gz":
      return "macOS .app.tar.gz";
    case "nsis_exe":
      return "Windows NSIS 安装包";
    case "msi":
      return "Windows MSI 安装包";
    case "zip":
      return "Windows 便携压缩包";
    default:
      return null;
  }
}

const SOURCE_MODES: { id: UpdateSourceMode; label: string; hint: string }[] = [
  {
    id: "github_then_server",
    label: "GitHub 优先 → 宝塔备用",
    hint: "先连接 GitHub Releases，不可达时自动切换宝塔服务器",
  },
  { id: "github_only", label: "仅 GitHub", hint: "只从 GitHub Releases 检查与下载" },
  { id: "server_only", label: "仅宝塔服务器", hint: "直连个人服务器，国内访问最稳" },
  { id: "custom", label: "自定义地址", hint: "指定任意 HTTPS latest.json 清单地址" },
];

export function SoftwareUpdateView({
  updaterState,
  report,
  checking,
  onCheckNow,
  onUpdaterStateChanged,
  onNotify,
}: SoftwareUpdateViewProps) {
  const cfg = updaterState?.config;
  const [autoCheck, setAutoCheck] = useState(cfg?.auto_check_on_startup ?? true);
  const [channel, setChannel] = useState<UpdateChannel>(cfg?.channel ?? "stable");
  const [sourceMode, setSourceMode] = useState<UpdateSourceMode>(
    cfg?.source_mode ?? "github_then_server"
  );
  const [githubRepo, setGithubRepo] = useState(
    cfg?.github_repo ?? "Muamu925/creative-toolbox"
  );
  const [serverBaseUrl, setServerBaseUrl] = useState(
    cfg?.server_base_url ?? "https://toolbox.nichuan.shop/updates"
  );
  const [customUrl, setCustomUrl] = useState(cfg?.custom_manifest_url ?? "");
  const [saving, setSaving] = useState(false);

  // Watermelon Layered Progressive Disclosure state
  const [advancedOpen, setAdvancedOpen] = useState(false);

  // Watermelon Labeled Progress Indicator state
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<UpdateDownloadProgress | null>(null);
  const [stagedPkg, setStagedPkg] = useState<StagedUpdatePackage | null>(null);
  const [applying, setApplying] = useState(false);

  // Watermelon Copy Confirm tactile morph state
  const [copiedSha, setCopiedSha] = useState(false);
  const [syncingAip, setSyncingAip] = useState(false);

  useEffect(() => {
    if (!cfg) return;
    setAutoCheck(cfg.auto_check_on_startup);
    setChannel(cfg.channel);
    setSourceMode(cfg.source_mode);
    setGithubRepo(cfg.github_repo);
    setServerBaseUrl(cfg.server_base_url);
    setCustomUrl(cfg.custom_manifest_url);
  }, [cfg]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    void listenUpdaterProgress((p) => {
      setProgress(p);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const probeById = useMemo(() => {
    const map = new Map<string, (typeof report extends null ? never : NonNullable<typeof report>["probes"][number])>();
    for (const p of report?.probes ?? []) {
      map.set(p.id, p);
    }
    return map;
  }, [report]);

  const handleSaveConfig = async (
    overrides?: Partial<{
      autoCheck: boolean;
      channel: UpdateChannel;
      sourceMode: UpdateSourceMode;
      clearSkipped: boolean;
    }>
  ) => {
    setSaving(true);
    try {
      const next = await saveUpdaterConfig({
        auto_check_on_startup: overrides?.autoCheck ?? autoCheck,
        channel: overrides?.channel ?? channel,
        source_mode: overrides?.sourceMode ?? sourceMode,
        github_repo: githubRepo,
        server_base_url: serverBaseUrl,
        custom_manifest_url: customUrl,
        clear_skipped_version: overrides?.clearSkipped ?? false,
      });
      onUpdaterStateChanged(next);
      onNotify("更新源配置已保存");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "保存更新配置失败");
    } finally {
      setSaving(false);
    }
  };

  const handleStartDownload = async () => {
    if (!report?.asset || !report.latest_version) {
      onNotify("当前发布清单未包含本机平台的安装包");
      return;
    }
    const urls = [report.asset.url, ...(report.asset.mirrors ?? [])].filter(Boolean);
    setDownloading(true);
    setStagedPkg(null);
    setProgress({
      phase: "connecting",
      source_url: urls[0] ?? "",
      downloaded_bytes: 0,
      total_bytes: report.asset.size_bytes ?? null,
      percent: 0,
      speed_bps: 0,
      message: "正在连接主更新源...",
    });
    try {
      const staged = await downloadAppUpdate(
        report.latest_version,
        urls,
        report.asset.sha256,
        report.asset.package_kind ?? null
      );
      setStagedPkg(staged);
      onNotify(`v${staged.version} 校验通过并准备就绪`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "更新下载失败");
      setProgress(null);
    } finally {
      setDownloading(false);
    }
  };

  const handleApplyAndRestart = async () => {
    if (!stagedPkg) return;
    setApplying(true);
    try {
      const receipt = await applyAppUpdateAndRestart(stagedPkg.staged_app_path);
      onNotify(receipt.message);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "应用更新失败");
    } finally {
      setApplying(false);
    }
  };

  const handleSkipVersion = async (ver: string) => {
    try {
      const next = await skipUpdateVersion(ver);
      onUpdaterStateChanged(next);
      onNotify(`已跳过 v${ver}，后续启动不再提醒该版本`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "操作失败");
    }
  };

  const handleCopySha = async (sha: string) => {
    try {
      await navigator.clipboard.writeText(sha);
      setCopiedSha(true);
      window.setTimeout(() => setCopiedSha(false), 1600);
    } catch {
      onNotify("复制 SHA-256 失败");
    }
  };

  const handleSyncAip = async (pluginsDir: string) => {
    setSyncingAip(true);
    try {
      await installAipPlugin(pluginsDir);
      const refreshedAip = await checkAipSyncStatus();
      if (updaterState) {
        onUpdaterStateChanged({ ...updaterState, aip_sync: refreshedAip });
      }
      onNotify("Illustrator 原生插件已同步至最新版本，重启 Illustrator 后生效");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "同步插件失败");
    } finally {
      setSyncingAip(false);
    }
  };

  const hasUpdate =
    report?.status === "update_available" || report?.status === "skipped";
  const activePlatformKey = updaterState?.platform_key ?? report?.platform_key ?? "";
  const isWindows = activePlatformKey.startsWith("windows-");
  const packageKindLabel = formatPackageKind(report?.asset?.package_kind);
  const aipOutdatedHosts = isWindows
    ? []
    : (updaterState?.aip_sync.hosts ?? []).filter(
        (h) => h.state === "update_available"
      );

  return (
    <div className="space-y-5">
      {/* 1. Watermelon Deployment Card — Version & Release Status */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            版本与在线更新
          </h2>
          <span className="tabular-nums text-[11.5px] text-[var(--ink-muted)]">
            上次检查：{formatShortTime(report?.checked_at ?? cfg?.last_checked_at)}
          </span>
        </div>

        <div className="apple-group-padded space-y-4 p-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <AppleIconBadge
                icon={hasUpdate ? ArrowUpCircle : ShieldCheck}
                tone={hasUpdate ? "blue" : "green"}
                size="lg"
              />
              <div>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-[15px] font-semibold tracking-tight text-[var(--ink-primary)]">
                    创作工具箱 v{updaterState?.current_version ?? "2.0.0"}
                  </span>
                  <span className="rounded-full bg-[var(--bg-pill-search)] px-2 py-0.5 text-[11px] font-medium text-[var(--ink-secondary)]">
                    {channel === "beta" ? "测试版通道" : "稳定版通道"}
                  </span>
                  {updaterState?.platform_label && (
                    <span className="rounded-full bg-[var(--bg-pill-search)] px-2 py-0.5 font-mono text-[10.5px] text-[var(--ink-muted)]">
                      {updaterState.platform_label}
                    </span>
                  )}
                  {report?.status === "up_to_date" && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-[var(--apple-green-soft)] px-2 py-0.5 text-[11px] font-medium text-[var(--apple-green)]">
                      <CheckCircle2 className="h-3 w-3" />
                      已是最新
                    </span>
                  )}
                  {hasUpdate && report?.latest_version && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-[var(--apple-blue-soft)] px-2 py-0.5 text-[11px] font-semibold text-[var(--apple-blue-ink)]">
                      发现 v{report.latest_version}
                    </span>
                  )}
                </div>
                <p className="mt-0.5 text-[12px] text-[var(--ink-muted)]">
                  {report?.status === "error"
                    ? report.error_message
                    : report?.matched_source_label
                      ? `本次命中源：${report.matched_source_label} · 平台 ${report.platform_key}`
                      : "优先 GitHub Releases，不可达时自动回退宝塔个人服务器"}
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={checking || downloading}
                onClick={() => void onCheckNow(true, false)}
                className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${checking ? "animate-spin" : ""}`}
                  strokeWidth={2}
                />
                <span>{checking ? "检查中..." : "检查更新"}</span>
              </button>
            </div>
          </div>

          {/* Expanded Release Notes + Download / Install Action (Deployment Card Body) */}
          <AnimatePresence initial={false}>
            {hasUpdate && report?.latest_version && (
              <motion.div
                key="release-notes-box"
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: "auto" }}
                exit={{ opacity: 0, height: 0 }}
                transition={{ type: "spring", stiffness: 360, damping: 32 }}
                className="overflow-hidden"
              >
                <div className="space-y-3 rounded-[14px] border border-[var(--divider)] bg-[var(--bg-pill-search)]/55 p-3.5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <span className="text-[13px] font-semibold text-[var(--ink-primary)]">
                        新版本 v{report.latest_version}
                      </span>
                      {report.asset?.size_bytes && (
                        <span className="tabular-nums text-[11.5px] text-[var(--ink-muted)]">
                          {formatBytes(report.asset.size_bytes)}
                        </span>
                      )}
                      {packageKindLabel && (
                        <span className="rounded bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10.5px] text-[var(--ink-secondary)]">
                          {packageKindLabel}
                        </span>
                      )}
                      {report.pub_date && (
                        <span className="text-[11.5px] text-[var(--ink-muted)]">
                          · {formatShortTime(report.pub_date)}
                        </span>
                      )}
                    </div>

                    {report.asset?.sha256 && (
                      <motion.button
                        type="button"
                        whileTap={{ scale: 0.96 }}
                        onClick={() => void handleCopySha(report.asset!.sha256)}
                        className={`inline-flex h-6 items-center gap-1 rounded-full px-2.5 font-mono text-[10.5px] transition-colors ${
                          copiedSha
                            ? "bg-[var(--apple-green)] text-white"
                            : "bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                        }`}
                      >
                        {copiedSha ? (
                          <>
                            <Check className="h-3 w-3" />
                            <span>已复制 SHA-256</span>
                          </>
                        ) : (
                          <>
                            <Copy className="h-3 w-3" />
                            <span>SHA256 {report.asset.sha256.slice(0, 10)}…</span>
                          </>
                        )}
                      </motion.button>
                    )}
                  </div>

                  {report.notes.trim() && (
                    <div className="max-h-40 overflow-y-auto whitespace-pre-wrap rounded-[10px] bg-[var(--bg-surface)]/80 px-3 py-2.5 text-[12.5px] leading-relaxed text-[var(--ink-secondary)]">
                      {report.notes}
                    </div>
                  )}

                  {/* Watermelon Labeled Progress Indicator */}
                  <AnimatePresence initial={false}>
                    {progress && (
                      <motion.div
                        key="labeled-progress"
                        initial={{ opacity: 0, y: -4 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -4 }}
                        className="space-y-2 rounded-[12px] border border-[var(--divider)] bg-[var(--bg-surface)] px-3.5 py-2.5"
                      >
                        <div className="flex items-center justify-between gap-2 text-[12px]">
                          <span className="flex items-center gap-2 font-medium text-[var(--ink-primary)]">
                            <span
                              className={`h-2 w-2 rounded-full ${
                                progress.phase === "ready"
                                  ? "bg-[var(--apple-green)]"
                                  : "animate-pulse bg-[var(--apple-blue)]"
                              }`}
                            />
                            <span>{progress.message}</span>
                          </span>
                          <span className="tabular-nums font-mono text-[11.5px] text-[var(--ink-muted)]">
                            {progress.percent}%
                            {progress.speed_bps > 0
                              ? ` · ${formatSpeed(progress.speed_bps)}`
                              : ""}
                          </span>
                        </div>
                        <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
                          <motion.div
                            className="h-full rounded-full"
                            initial={{ width: 0 }}
                            animate={{ width: `${Math.max(4, progress.percent)}%` }}
                            transition={{ type: "spring", stiffness: 260, damping: 28 }}
                            style={{
                              background:
                                progress.phase === "ready"
                                  ? "var(--apple-green)"
                                  : "var(--apple-blue)",
                            }}
                          />
                        </div>
                      </motion.div>
                    )}
                  </AnimatePresence>

                  <div className="flex flex-wrap items-center justify-end gap-2 pt-1">
                    {downloading ? (
                      <button
                        type="button"
                        onClick={() => void cancelAppUpdateDownload()}
                        className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
                      >
                        <X className="h-3.5 w-3.5" />
                        <span>取消下载</span>
                      </button>
                    ) : stagedPkg ? (
                      <button
                        type="button"
                        disabled={applying}
                        onClick={() => void handleApplyAndRestart()}
                        className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        <span>
                          {applying
                            ? isWindows
                              ? "正在启动安装程序..."
                              : "准备重启..."
                            : isWindows
                              ? "启动新版安装程序"
                              : "立即重启并更新"}
                        </span>
                      </button>
                    ) : (
                      <>
                        <button
                          type="button"
                          onClick={() =>
                            void handleSkipVersion(report.latest_version!)
                          }
                          className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
                        >
                          跳过此版本
                        </button>
                        <button
                          type="button"
                          disabled={!report.asset}
                          onClick={() => void handleStartDownload()}
                          className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
                        >
                          <CloudDownload className="h-3.5 w-3.5" />
                          <span>下载并验证安装包</span>
                        </button>
                      </>
                    )}
                  </div>
                </div>
              </motion.div>
            )}
          </AnimatePresence>

          {/* Bundled Illustrator .aip Sync Banner */}
          {aipOutdatedHosts.length > 0 && (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-[12px] border border-[rgba(255,149,0,0.32)] bg-[var(--apple-orange-soft)] px-3.5 py-2.5">
              <div className="flex items-center gap-2 text-[12.5px] text-[var(--ink-primary)]">
                <AlertTriangle className="h-4 w-4 shrink-0 text-[var(--apple-orange)]" />
                <span>
                  检测到 {aipOutdatedHosts.map((h) => h.app_name).join("、")} 中的{" "}
                  <code className="font-mono text-[11.5px]">CTTextRecovery.aip</code>{" "}
                  落后于当前内置版本
                </span>
              </div>
              <button
                type="button"
                disabled={syncingAip}
                onClick={() =>
                  void handleSyncAip(aipOutdatedHosts[0].plugins_dir)
                }
                className="apple-btn apple-btn-primary h-7 px-3 text-[11.5px]"
              >
                <HardDriveDownload className="h-3.5 w-3.5" />
                <span>{syncingAip ? "同步中..." : "一键同步升级插件"}</span>
              </button>
            </div>
          )}
        </div>
      </section>

      {/* 2. Watermelon Integration Card — Multi-Source Priority & Live Reachability */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            多源分发与连通状态（按优先级自动回退）
          </h2>
          <button
            type="button"
            disabled={checking}
            onClick={() => void onCheckNow(true, true)}
            className="inline-flex items-center gap-1 text-[11.5px] text-[var(--ink-muted)] transition-colors hover:text-[var(--ink-primary)]"
          >
            <RefreshCw className={`h-3 w-3 ${checking ? "animate-spin" : ""}`} />
            <span>测试全部源连通性</span>
          </button>
        </div>

        <div className="apple-group">
          {(updaterState?.resolved_sources ?? []).map((src) => {
            const probe = probeById.get(src.id);
            const Icon =
              src.id === "github"
                ? Globe
                : src.id === "server"
                  ? Server
                  : Link2;
            const tone =
              src.id === "github"
                ? "indigo"
                : src.id === "server"
                  ? "blue"
                  : "teal";
            return (
              <div key={`${src.id}-${src.priority}`} className="apple-row gap-3">
                <AppleIconBadge icon={Icon} tone={tone} size="sm" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="rounded bg-[var(--bg-pill-search)] px-1.5 py-0.5 font-mono text-[10px] font-semibold text-[var(--ink-secondary)]">
                      #{src.priority}
                    </span>
                    <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                      {src.label}
                    </span>
                    {src.priority === 1 && (
                      <span className="text-[11px] text-[var(--apple-blue-ink)]">
                        首选
                      </span>
                    )}
                    {src.priority > 1 && (
                      <span className="text-[11px] text-[var(--ink-muted)]">
                        自动回退
                      </span>
                    )}
                  </div>
                  <p className="truncate font-mono text-[11px] text-[var(--ink-muted)]">
                    {src.url}
                  </p>
                </div>

                <div className="flex shrink-0 items-center gap-1.5 text-[11.5px]">
                  {probe ? (
                    <>
                      <span
                        className={`h-2 w-2 rounded-full ${
                          probe.reachable
                            ? "bg-[var(--apple-green)]"
                            : "bg-[var(--apple-orange)]"
                        }`}
                      />
                      <span
                        className={`tabular-nums ${
                          probe.reachable
                            ? "text-[var(--apple-green)]"
                            : "text-[var(--ink-muted)]"
                        }`}
                      >
                        {probe.reachable
                          ? `${probe.latency_ms} ms${probe.detail ? ` · ${probe.detail}` : ""}`
                          : probe.detail ?? "不可达"}
                      </span>
                    </>
                  ) : (
                    <span className="text-[var(--ink-muted)]">待检测</span>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* 3. Watermelon Layered Progressive Disclosure — Update Strategy & Source Config */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          更新策略与源地址设置
        </h2>
        <div className="apple-group">
          <div className="apple-row gap-3">
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-medium text-[var(--ink-primary)]">
                启动时静默检查更新
              </p>
              <p className="text-[11.5px] text-[var(--ink-muted)]">
                延迟 3 秒在后台静默检查，仅在顶栏温和提示，绝不弹窗打断创作。
              </p>
            </div>
            <AppleSwitch
              checked={autoCheck}
              disabled={saving}
              onChange={(nextVal) => {
                setAutoCheck(nextVal);
                void handleSaveConfig({ autoCheck: nextVal });
              }}
              aria-label="启动时静默检查更新"
            />
          </div>

          <div className="apple-row flex-wrap gap-3">
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-medium text-[var(--ink-primary)]">
                更新通道
              </p>
              <p className="text-[11.5px] text-[var(--ink-muted)]">
                稳定版读取 latest.json；测试版读取 latest-beta.json。
              </p>
            </div>
            <SegmentedTabs
              id="updater-channel-tabs"
              value={channel}
              onChange={(v) => {
                const nextCh = v as UpdateChannel;
                setChannel(nextCh);
                void handleSaveConfig({ channel: nextCh });
              }}
              options={[
                { id: "stable", label: "稳定版" },
                { id: "beta", label: "测试版" },
              ]}
            />
          </div>

          <div className="apple-row flex-col items-stretch gap-2.5 py-3">
            <div className="flex items-center justify-between">
              <p className="text-[13px] font-medium text-[var(--ink-primary)]">
                更新源优先级模式
              </p>
              <span className="text-[11.5px] text-[var(--ink-muted)]">
                {SOURCE_MODES.find((m) => m.id === sourceMode)?.hint}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
              {SOURCE_MODES.map((m) => {
                const active = sourceMode === m.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => {
                      setSourceMode(m.id);
                      if (m.id !== "custom" || customUrl.trim()) {
                        void handleSaveConfig({ sourceMode: m.id });
                      } else {
                        setAdvancedOpen(true);
                      }
                    }}
                    className={`rounded-[10px] border px-2.5 py-2 text-left text-[12px] font-medium transition-all ${
                      active
                        ? "border-[var(--apple-blue)] bg-[var(--apple-blue-soft)] text-[var(--apple-blue-ink)]"
                        : "border-[var(--divider)] bg-transparent text-[var(--ink-secondary)] hover:bg-[var(--bg-row-hover)]"
                    }`}
                  >
                    {m.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Progressive Disclosure Trigger */}
          <button
            type="button"
            onClick={() => setAdvancedOpen((v) => !v)}
            className="apple-row w-full gap-2.5 text-left"
          >
            <SlidersHorizontal className="h-4 w-4 text-[var(--ink-muted)]" />
            <span className="flex-1 text-[13px] font-medium text-[var(--ink-primary)]">
              配置 GitHub 仓库、宝塔服务器与自定义清单地址
            </span>
            {advancedOpen ? (
              <ChevronDown className="h-4 w-4 text-[var(--ink-muted)]" />
            ) : (
              <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" />
            )}
          </button>

          <AnimatePresence initial={false}>
            {advancedOpen && (
              <motion.div
                key="advanced-source-fields"
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: "auto" }}
                exit={{ opacity: 0, height: 0 }}
                transition={{ type: "spring", stiffness: 360, damping: 32 }}
                className="overflow-hidden"
              >
                <div className="space-y-3 border-t border-[var(--divider)] bg-[var(--bg-pill-search)]/40 px-4 py-3.5">
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <label className="space-y-1">
                      <span className="text-[11.5px] font-medium text-[var(--ink-secondary)]">
                        GitHub 仓库（owner/repo）
                      </span>
                      <input
                        value={githubRepo}
                        onChange={(e) => setGithubRepo(e.target.value)}
                        placeholder="Muamu925/creative-toolbox"
                        className="apple-input w-full font-mono text-[12px]"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="text-[11.5px] font-medium text-[var(--ink-secondary)]">
                        宝塔个人服务器基准地址（HTTPS）
                      </span>
                      <input
                        value={serverBaseUrl}
                        onChange={(e) => setServerBaseUrl(e.target.value)}
                        placeholder="https://toolbox.nichuan.shop/updates"
                        className="apple-input w-full font-mono text-[12px]"
                      />
                    </label>
                  </div>

                  <label className="block space-y-1">
                    <span className="text-[11.5px] font-medium text-[var(--ink-secondary)]">
                      自定义清单 URL（可选，指向完整 latest.json）
                    </span>
                    <input
                      value={customUrl}
                      onChange={(e) => setCustomUrl(e.target.value)}
                      placeholder="https://example.com/creative-toolbox/latest.json"
                      className="apple-input w-full font-mono text-[12px]"
                    />
                  </label>

                  <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                    <div className="text-[11.5px] text-[var(--ink-muted)]">
                      {cfg?.skipped_version ? (
                        <button
                          type="button"
                          onClick={() => void handleSaveConfig({ clearSkipped: true })}
                          className="text-[var(--apple-blue-ink)] hover:underline"
                        >
                          已跳过 v{cfg.skipped_version}（点击恢复提醒）
                        </button>
                      ) : (
                        <span>所有远端更新地址均强制校验 HTTPS 与安装包 SHA-256。</span>
                      )}
                    </div>
                    <button
                      type="button"
                      disabled={saving}
                      onClick={() => void handleSaveConfig()}
                      className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
                    >
                      {saving ? "保存中..." : "保存源地址"}
                    </button>
                  </div>
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      </section>
    </div>
  );
}
