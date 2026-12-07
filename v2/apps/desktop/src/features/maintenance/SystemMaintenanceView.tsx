import {
  CheckCircle2,
  CheckSquare,
  ChevronDown,
  ChevronRight,
  Coffee,
  ExternalLink,
  Network,
  PackageCheck,
  RefreshCw,
  ShieldAlert,
  Square,
  Trash2,
  XCircle,
} from "lucide-react";
import { useEffect, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import { AppleSwitch } from "../../components/AppleSwitch";
import {
  createDesktopShortcut,
  getDesktopShortcutStatus,
  removeDesktopShortcut,
  type DesktopShortcutStatus,
} from "../../lib/system";
import {
  checkBrewUpdates,
  getKeepAwakeStatus,
  listListeningPorts,
  scanAppLeftovers,
  stopPortProcess,
  toggleKeepAwake,
  trashAppLeftoverPaths,
  type BrewUpdateReport,
  type InstalledAppAudit,
  type ListeningPortEntry,
} from "../../lib/toolkit";

interface SystemMaintenanceViewProps {
  platform?: string;
  onNotify: (msg: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function SystemMaintenanceView({
  platform,
  onNotify,
}: SystemMaintenanceViewProps) {
  const isWindows = platform === "windows";
  const trashLabel = isWindows ? "回收站" : "废纸篓";
  const pkgMgrLabel = isWindows ? "Winget" : "Homebrew";
  const [keepAwake, setKeepAwake] = useState(false);
  const [awakeBusy, setAwakeBusy] = useState(false);
  const [shortcut, setShortcut] = useState<DesktopShortcutStatus | null>(null);
  const [shortcutBusy, setShortcutBusy] = useState(false);

  const [ports, setPorts] = useState<ListeningPortEntry[]>([]);
  const [portsLoading, setPortsLoading] = useState(false);

  const [apps, setApps] = useState<InstalledAppAudit[]>([]);
  const [appsLoading, setAppsLoading] = useState(false);
  const [expandedBundle, setExpandedBundle] = useState<string | null>(null);
  const [selectedLeftovers, setSelectedLeftovers] = useState<Set<string>>(new Set());
  const [trashing, setTrashing] = useState(false);

  const [brewReport, setBrewReport] = useState<BrewUpdateReport | null>(null);
  const [brewLoading, setBrewLoading] = useState(false);

  const refreshPorts = async () => {
    setPortsLoading(true);
    try {
      setPorts(await listListeningPorts());
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "端口扫描失败");
    } finally {
      setPortsLoading(false);
    }
  };

  const refreshApps = async () => {
    setAppsLoading(true);
    try {
      const list = await scanAppLeftovers();
      setApps(list);
      setSelectedLeftovers(new Set());
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "应用残留扫描失败");
    } finally {
      setAppsLoading(false);
    }
  };

  const refreshBrew = async () => {
    setBrewLoading(true);
    try {
      setBrewReport(await checkBrewUpdates());
    } catch (err) {
      onNotify(err instanceof Error ? err.message : `${pkgMgrLabel} 更新检测失败`);
    } finally {
      setBrewLoading(false);
    }
  };

  useEffect(() => {
    void getKeepAwakeStatus().then(setKeepAwake).catch(() => {});
    void getDesktopShortcutStatus().then(setShortcut).catch(() => {});
    void refreshPorts();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleCreateShortcut = async () => {
    setShortcutBusy(true);
    try {
      const next = await createDesktopShortcut();
      setShortcut(next);
      onNotify(
        next.shortcut_path
          ? `已创建桌面快捷方式：${next.shortcut_path}`
          : "已创建桌面快捷方式"
      );
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "创建桌面快捷方式失败");
    } finally {
      setShortcutBusy(false);
    }
  };

  const handleRemoveShortcut = async () => {
    setShortcutBusy(true);
    try {
      const next = await removeDesktopShortcut();
      setShortcut(next);
      onNotify("已移除桌面快捷方式");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "移除桌面快捷方式失败");
    } finally {
      setShortcutBusy(false);
    }
  };

  const handleToggleAwake = async () => {
    setAwakeBusy(true);
    try {
      const next = await toggleKeepAwake();
      setKeepAwake(next);
      onNotify(next ? "已开启防休眠守护（工具箱退出时自动释放）" : "已关闭防休眠守护");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "切换防休眠失败");
    } finally {
      setAwakeBusy(false);
    }
  };

  const handleStopPort = async (entry: ListeningPortEntry) => {
    try {
      const next = await stopPortProcess(entry.pid);
      setPorts(next);
      onNotify(`已向 ${entry.process_name} (PID ${entry.pid}) 发送终止信号`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "停止进程失败");
    }
  };

  const toggleLeftoverPath = (p: string) => {
    setSelectedLeftovers((prev) => {
      const next = new Set(prev);
      if (next.has(p)) next.delete(p);
      else next.add(p);
      return next;
    });
  };

  const handleTrashSelectedLeftovers = async () => {
    if (selectedLeftovers.size === 0) return;
    setTrashing(true);
    try {
      const report = await trashAppLeftoverPaths([...selectedLeftovers]);
      onNotify(
        `已安全移入${trashLabel} ${report.moved_count} 项（释放 ${formatBytes(report.freed_bytes)}）`
      );
      await refreshApps();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : `移入${trashLabel}失败`);
    } finally {
      setTrashing(false);
    }
  };

  return (
    <div className="space-y-5">
      {/* 0. Desktop Shortcut Quick Access */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          桌面快捷方式
        </h2>
        <div className="apple-group">
          <div className="apple-row flex-wrap gap-3">
            <AppleIconBadge
              icon={shortcut?.exists ? CheckCircle2 : ExternalLink}
              tone={shortcut?.exists ? "green" : "blue"}
              size="md"
            />
            <div className="min-w-0 flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <p className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                  {isWindows
                    ? "Windows 桌面快捷方式（.lnk）"
                    : "macOS 桌面快捷替身（.app）"}
                </p>
                {shortcut && (
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10.5px] font-medium ${
                      shortcut.exists
                        ? "bg-[var(--apple-green-soft)] text-[var(--apple-green)]"
                        : "bg-[var(--bg-pill-search)] text-[var(--ink-muted)]"
                    }`}
                  >
                    {shortcut.exists ? "已添加到桌面" : "尚未创建"}
                  </span>
                )}
              </div>
              <p className="text-[11.5px] text-[var(--ink-muted)]">
                {shortcut?.note ??
                  (isWindows
                    ? "一键在桌面生成「创作工具箱 v2.lnk」（兼容 OneDrive 桌面路径；NSIS 安装包也会默认创建）。"
                    : "一键在桌面创建指向应用本体的轻量替身，不占用额外空间。")}
              </p>
              {shortcut?.shortcut_path && (
                <p className="mt-0.5 truncate font-mono text-[10.5px] text-[var(--ink-muted)]">
                  {shortcut.shortcut_path}
                </p>
              )}
            </div>
            <div className="flex shrink-0 items-center gap-2">
              {shortcut?.exists ? (
                <>
                  <button
                    type="button"
                    disabled={shortcutBusy || !shortcut.supported}
                    onClick={() => void handleCreateShortcut()}
                    className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                  >
                    <RefreshCw
                      className={`h-3 w-3 ${shortcutBusy ? "animate-spin" : ""}`}
                    />
                    <span>重新生成</span>
                  </button>
                  <button
                    type="button"
                    disabled={shortcutBusy}
                    onClick={() => void handleRemoveShortcut()}
                    className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px] text-[var(--apple-red)]"
                  >
                    <Trash2 className="h-3 w-3" />
                    <span>移除</span>
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  disabled={shortcutBusy || shortcut?.supported === false}
                  onClick={() => void handleCreateShortcut()}
                  className="apple-btn apple-btn-primary h-7 px-3 text-[11.5px]"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                  <span>{shortcutBusy ? "创建中..." : "添加到桌面"}</span>
                </button>
              )}
            </div>
          </div>
        </div>
      </section>

      {/* 1. Keep-Awake Guard */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          渲染与导出防休眠
        </h2>
        <div className="apple-group">
          <div className="apple-row gap-3">
            <AppleIconBadge icon={Coffee} tone="orange" size="md" />
            <div className="min-w-0 flex-1">
              <p className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                {isWindows
                  ? "长任务防休眠守护（Windows SetThreadExecutionState）"
                  : "长任务防休眠守护（macOS caffeinate）"}
              </p>
              <p className="text-[11.5px] text-[var(--ink-muted)]">
                导出视频、批处理大图或 AI 推理时阻止系统与显示器休眠；退出工具箱后自动释放。
              </p>
            </div>
            <AppleSwitch
              checked={keepAwake}
              disabled={awakeBusy}
              onChange={() => void handleToggleAwake()}
              aria-label="切换防休眠守护"
            />
          </div>
        </div>
      </section>

      {/* 2. Local Listening TCP Ports */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            本机 TCP 监听端口（{ports.length}）
          </h2>
          <button
            type="button"
            onClick={() => void refreshPorts()}
            disabled={portsLoading}
            className="inline-flex items-center gap-1 text-[11.5px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
          >
            <RefreshCw className={`h-3 w-3 ${portsLoading ? "animate-spin" : ""}`} />
            <span>刷新端口</span>
          </button>
        </div>

        <div className="apple-group">
          {ports.length === 0 ? (
            <div className="px-4 py-6 text-center text-[12.5px] text-[var(--ink-muted)]">
              未检测到活跃的本机 TCP 监听端口。
            </div>
          ) : (
            ports.map((p) => (
              <div key={`${p.pid}-${p.port}`} className="apple-row gap-3">
                <AppleIconBadge
                  icon={Network}
                  tone={p.safe_to_stop ? "blue" : "graphite"}
                  size="sm"
                />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="tabular-nums font-mono text-[13px] font-semibold text-[var(--ink-primary)]">
                      :{p.port}
                    </span>
                    <span className="truncate text-[13px] text-[var(--ink-primary)]">
                      {p.process_name}
                    </span>
                    <span className="tabular-nums text-[11px] text-[var(--ink-muted)]">
                      PID {p.pid} · {p.user}
                    </span>
                  </div>
                  <p className="truncate font-mono text-[11px] text-[var(--ink-muted)]">
                    {p.address} ({p.protocol})
                  </p>
                </div>
                {p.safe_to_stop ? (
                  <button
                    type="button"
                    onClick={() => void handleStopPort(p)}
                    className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px] text-[var(--apple-red)]"
                  >
                    <XCircle className="h-3.5 w-3.5" />
                    <span>停止进程</span>
                  </button>
                ) : (
                  <span className="text-[11px] text-[var(--ink-muted)]">系统受保护</span>
                )}
              </div>
            ))
          )}
        </div>
      </section>

      {/* 3. App Leftovers Deep Audit (Trash-first) */}
      <section className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2 px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            第三方应用关联缓存与残留审计（仅移入{trashLabel}）
          </h2>
          <div className="flex items-center gap-2">
            {selectedLeftovers.size > 0 && (
              <button
                type="button"
                disabled={trashing}
                onClick={() => void handleTrashSelectedLeftovers()}
                className="apple-btn apple-btn-primary h-7 px-3 text-[11.5px]"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>
                  {trashing ? "移入中..." : `移入${trashLabel} (${selectedLeftovers.size})`}
                </span>
              </button>
            )}
            <button
              type="button"
              onClick={() => void refreshApps()}
              disabled={appsLoading}
              className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
            >
              <RefreshCw className={`h-3 w-3 ${appsLoading ? "animate-spin" : ""}`} />
              <span>
                {apps.length > 0
                  ? "重新扫描"
                  : isWindows
                    ? "扫描应用缓存目录"
                    : "扫描 /Applications"}
              </span>
            </button>
          </div>
        </div>

        <div className="apple-group">
          {apps.length === 0 ? (
            <div className="px-4 py-6 text-center text-[12.5px] text-[var(--ink-muted)]">
              {isWindows
                ? "点击「扫描应用缓存目录」按需定位各应用在 AppData (Local / Roaming) 下的缓存与支持目录（不会删除应用本体）。"
                : "点击「扫描 /Applications」按需定位各应用在 ~/Library 下的缓存、支持文件与偏好配置（不会删除应用本体）。"}
            </div>
          ) : (
            apps.slice(0, 30).map((app) => {
              const isOpen = expandedBundle === app.bundle_id;
              return (
                <div key={app.bundle_id} className="border-b border-[var(--divider)] last:border-b-0">
                  <button
                    type="button"
                    onClick={() =>
                      setExpandedBundle(isOpen ? null : app.bundle_id)
                    }
                    className="apple-row w-full gap-3 text-left"
                  >
                    {isOpen ? (
                      <ChevronDown className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" />
                    ) : (
                      <ChevronRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" />
                    )}
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px] font-medium text-[var(--ink-primary)]">
                        {app.app_name}
                      </p>
                      <p className="truncate font-mono text-[11px] text-[var(--ink-muted)]">
                        {app.bundle_id} · {app.leftovers.length} 项关联目录
                      </p>
                    </div>
                    <span className="tabular-nums text-[12px] font-medium text-[var(--ink-secondary)]">
                      {formatBytes(app.leftover_bytes)}
                    </span>
                  </button>

                  {isOpen && app.leftovers.length > 0 && (
                    <div className="space-y-1 bg-[var(--bg-pill-search)]/50 px-4 py-2.5">
                      {app.leftovers.map((lf) => {
                        const checked = selectedLeftovers.has(lf.path);
                        return (
                          <button
                            key={lf.path}
                            type="button"
                            onClick={() => toggleLeftoverPath(lf.path)}
                            className="flex w-full items-center gap-2.5 rounded-[8px] px-2 py-1.5 text-left hover:bg-[var(--bg-row-hover)]"
                          >
                            {checked ? (
                              <CheckSquare className="h-4 w-4 shrink-0 text-[var(--apple-blue)]" />
                            ) : (
                              <Square className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" />
                            )}
                            <span className="shrink-0 rounded bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10.5px] text-[var(--ink-secondary)]">
                              {lf.category}
                            </span>
                            <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-[var(--ink-muted)]">
                              {lf.path}
                            </span>
                            <span className="tabular-nums shrink-0 text-[11.5px] text-[var(--ink-secondary)]">
                              {formatBytes(lf.size_bytes)}
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </section>

      {/* 4. Homebrew Outdated Packages Checker */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            {pkgMgrLabel} 依赖包更新检查
          </h2>
          <button
            type="button"
            onClick={() => void refreshBrew()}
            disabled={brewLoading}
            className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
          >
            <RefreshCw className={`h-3 w-3 ${brewLoading ? "animate-spin" : ""}`} />
            <span>{brewLoading ? "检查中..." : "检查可更新包"}</span>
          </button>
        </div>

        <div className="apple-group">
          {!brewReport ? (
            <div className="px-4 py-6 text-center text-[12.5px] text-[var(--ink-muted)]">
              {isWindows
                ? "按需检查本机 Winget 软件包是否有可用更新（只读检测，不自动升级）。"
                : "按需检查本机 Homebrew Formula 与 Cask 是否有可用更新（只读检测，不自动升级）。"}
            </div>
          ) : !brewReport.brew_available ? (
            <div className="apple-row gap-3">
              <AppleIconBadge icon={ShieldAlert} tone="graphite" size="sm" />
              <p className="text-[12.5px] text-[var(--ink-secondary)]">
                {brewReport.note ?? `未检测到 ${pkgMgrLabel}`}
              </p>
            </div>
          ) : brewReport.outdated.length === 0 ? (
            <div className="apple-row gap-3">
              <AppleIconBadge icon={PackageCheck} tone="green" size="sm" />
              <p className="text-[12.5px] text-[var(--ink-primary)]">
                {brewReport.note ?? `所有 ${pkgMgrLabel} 软件包均为最新版本`}
              </p>
            </div>
          ) : (
            brewReport.outdated.map((pkg) => (
              <div key={`${pkg.kind}-${pkg.name}`} className="apple-row gap-3">
                <span className="rounded bg-[var(--bg-pill-search)] px-1.5 py-0.5 text-[10px] font-medium uppercase text-[var(--ink-muted)]">
                  {pkg.kind}
                </span>
                <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-[var(--ink-primary)]">
                  {pkg.name}
                </span>
                <span className="tabular-nums font-mono text-[11.5px] text-[var(--ink-muted)]">
                  {pkg.installed_version} →{" "}
                  <strong className="text-[var(--apple-blue-ink)]">
                    {pkg.current_version}
                  </strong>
                </span>
              </div>
            ))
          )}
        </div>
      </section>
    </div>
  );
}
