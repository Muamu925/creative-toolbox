import {
  Activity,
  AlertTriangle,
  ArrowRight,
  BatteryCharging,
  Box,
  CheckCircle2,
  ChevronsUpDown,
  ChevronRight,
  Coffee,
  Cpu,
  ExternalLink,
  FileUp,
  HardDrive,
  Hourglass,
  Layers,
  Monitor,
  PenTool,
  RefreshCw,
  Search,
  Sparkles,
  Thermometer,
  Trash2,
  Wifi,
  X,
  Zap,
} from "lucide-react";
import { lazy, Suspense, useEffect, useMemo, useState } from "react";
import { AppleIconBadge } from "../components/AppleIconBadge";
import { AppleSwitch } from "../components/AppleSwitch";
import { PluginCard } from "../components/PluginCard";
import { SegmentedTabs } from "../components/SegmentedTabs";
import {
  createDesktopShortcut,
  formatBytesGB,
  formatDurationChinese,
  getDesktopShortcutStatus,
  type ActivityDashboardSnapshot,
  type CreativeCategory,
  type DesktopShortcutStatus,
  type SystemHealthSnapshot,
} from "../lib/system";
import { pickFilesDialog } from "../lib/tauri";
import type { NavLocation, PluginRecord } from "../types/plugin";

const StorageCleanerView = lazy(() =>
  import("../features/cleaner/StorageCleanerView").then((m) => ({
    default: m.StorageCleanerView,
  }))
);
const SystemMaintenanceView = lazy(() =>
  import("../features/maintenance/SystemMaintenanceView").then((m) => ({
    default: m.SystemMaintenanceView,
  }))
);

interface WorkbenchPageProps {
  plugins: PluginRecord[];
  droppedFiles: string[];
  systemHealth: SystemHealthSnapshot | null;
  systemLoading: boolean;
  activity: ActivityDashboardSnapshot;
  autosaveTrackedCount: number;
  savedProfileCount: number;
  externalInstalledCount: number;
  externalTotalCount: number;
  runtimesReadyCount: number;
  runtimesTotalCount: number;
  onRefreshSystem: () => void;
  onToggleTelemetryHud: () => void;
  onRecordRestBreak: () => void;
  onSaveRestSettings: (enabled: boolean, intervalMinutes: number) => void;
  onSetDroppedFiles: (files: string[]) => void;
  onOpenPlugin: (pluginId: string, files?: string[]) => void;
  onNavigate: (loc: NavLocation) => void;
  onNotify: (message: string) => void;
}

function extractExtension(filePath: string): string {
  const base = filePath.split(/[/\\]/).pop() ?? "";
  const idx = base.lastIndexOf(".");
  if (idx <= 0 || idx === base.length - 1) return "";
  return base.slice(idx + 1).toLowerCase();
}

const CATEGORY_COLOR: Record<CreativeCategory, string> = {
  design: "#007AFF",
  media: "#FF9500",
  ai: "#30B0C7",
};

const CATEGORY_LABEL: Record<CreativeCategory, string> = {
  design: "设计创作",
  media: "音视频",
  ai: "AI 协作",
};

function powerLabel(health: SystemHealthSnapshot | null): {
  headline: string;
  detail: string;
  tone: "green" | "orange" | "blue";
} {
  if (!health) {
    return { headline: "--", detail: "等待采集", tone: "blue" };
  }
  const pct = health.battery_percent;
  const stateMap: Record<SystemHealthSnapshot["charging_state"], string> = {
    charging: "外接电源 · 充电中",
    charged: "外接电源 · 已充满",
    discharging: "电池供电",
    desktop: "外接电源",
    unknown: health.power_source === "ac" ? "外接电源" : "电源状态未知",
  };
  const baseDetail = stateMap[health.charging_state];
  const detail = health.battery_remaining_text
    ? `${baseDetail} · 余 ${health.battery_remaining_text}`
    : baseDetail;
  if (pct == null) {
    return {
      headline: health.power_source === "ac" ? "交流电源" : "电池",
      detail,
      tone: "green",
    };
  }
  return {
    headline: `${pct}%`,
    detail,
    tone: pct <= 20 && health.charging_state === "discharging" ? "orange" : "green",
  };
}

export function WorkbenchPage({
  plugins,
  droppedFiles,
  systemHealth,
  systemLoading,
  activity,
  autosaveTrackedCount,
  savedProfileCount,
  externalInstalledCount,
  externalTotalCount,
  runtimesReadyCount,
  runtimesTotalCount,
  onRefreshSystem,
  onToggleTelemetryHud,
  onRecordRestBreak,
  onSaveRestSettings,
  onSetDroppedFiles,
  onOpenPlugin,
  onNavigate,
  onNotify,
}: WorkbenchPageProps) {
  const [workbenchMode, setWorkbenchMode] = useState<
    "overview" | "cleaner" | "maintenance"
  >("overview");
  const [query, setQuery] = useState("");
  const [shortcutStatus, setShortcutStatus] =
    useState<DesktopShortcutStatus | null>(null);
  const [shortcutBusy, setShortcutBusy] = useState(false);

  useEffect(() => {
    void getDesktopShortcutStatus()
      .then(setShortcutStatus)
      .catch(() => {});
  }, [workbenchMode]);

  const handleQuickCreateShortcut = async () => {
    if (shortcutStatus?.exists) {
      setWorkbenchMode("maintenance");
      return;
    }
    setShortcutBusy(true);
    try {
      const next = await createDesktopShortcut();
      setShortcutStatus(next);
      onNotify(
        next.shortcut_path
          ? `已添加桌面快捷方式：${next.shortcut_path}`
          : "已创建桌面快捷方式"
      );
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "创建桌面快捷方式失败");
    } finally {
      setShortcutBusy(false);
    }
  };

  const enabledPlugins = useMemo(
    () => plugins.filter((p) => p.enabled),
    [plugins]
  );

  const droppedExtensions = useMemo(() => {
    const set = new Set<string>();
    for (const file of droppedFiles) {
      const ext = extractExtension(file);
      if (ext) set.add(ext);
    }
    return set;
  }, [droppedFiles]);

  const matchedPlugins = useMemo(() => {
    if (droppedExtensions.size === 0) return [];
    return enabledPlugins.filter((record) =>
      record.manifest.accepted_extensions.some((ext) => droppedExtensions.has(ext))
    );
  }, [enabledPlugins, droppedExtensions]);

  const matchedPluginIds = useMemo(
    () => new Set(matchedPlugins.map((r) => r.manifest.id)),
    [matchedPlugins]
  );

  const visiblePlugins = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = enabledPlugins.filter((record) => {
      if (!q) return true;
      const m = record.manifest;
      return (
        m.name.toLowerCase().includes(q) ||
        m.id.toLowerCase().includes(q) ||
        m.description.toLowerCase().includes(q) ||
        m.tags.some((t) => t.toLowerCase().includes(q)) ||
        m.accepted_extensions.some((ext) => ext.toLowerCase().includes(q))
      );
    });
    if (matchedPluginIds.size === 0) return filtered;
    return [...filtered].sort((a, b) => {
      const am = matchedPluginIds.has(a.manifest.id) ? 0 : 1;
      const bm = matchedPluginIds.has(b.manifest.id) ? 0 : 1;
      return am - bm;
    });
  }, [enabledPlugins, query, matchedPluginIds]);

  const handlePickFiles = async () => {
    try {
      const files = await pickFilesDialog();
      if (files.length > 0) {
        onSetDroppedFiles(files);
        onNotify(`已载入 ${files.length} 个文件`);
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "选择文件失败");
    }
  };

  const pwr = powerLabel(systemHealth);
  const diskPct = systemHealth?.disk_used_percent ?? 0;
  const memPct = systemHealth?.memory_used_percent ?? 0;
  const cpuPct = systemHealth?.cpu_usage_percent ?? 0;
  const primaryGpu = systemHealth?.primary_gpu ?? null;
  const gpuArch = systemHealth?.gpu_architecture ?? "unknown";
  const hasDiscreteGpu =
    Boolean(primaryGpu) && (gpuArch === "discrete" || gpuArch === "hybrid");
  const disks = systemHealth?.disks ?? [];
  const totalAvailableAllDisks = useMemo(
    () => disks.reduce((sum, d) => sum + d.available_bytes, 0),
    [disks]
  );
  const totalCapacityAllDisks = useMemo(
    () => disks.reduce((sum, d) => sum + d.total_bytes, 0),
    [disks]
  );
  const allDisksUsedPct =
    totalCapacityAllDisks > 0
      ? Math.min(
          100,
          Math.round(
            ((totalCapacityAllDisks - totalAvailableAllDisks) /
              totalCapacityAllDisks) *
              100
          )
        )
      : diskPct;
  const vramPct =
    primaryGpu?.vram_used_bytes != null &&
    primaryGpu?.vram_total_bytes != null &&
    primaryGpu.vram_total_bytes > 0
      ? Math.min(
          100,
          Math.round(
            (primaryGpu.vram_used_bytes / primaryGpu.vram_total_bytes) * 100
          )
        )
      : null;
  const secondaryGpus = useMemo(
    () =>
      (systemHealth?.gpus ?? []).filter(
        (g) => g.kind !== "virtual" && g.name !== primaryGpu?.name
      ),
    [systemHealth?.gpus, primaryGpu?.name]
  );

  const healthAlerts = useMemo(() => {
    const alerts: string[] = [];
    if (cpuPct >= 85) {
      alerts.push(`处理器高负载（${cpuPct}%）`);
    }
    if (
      primaryGpu?.temperature_celsius != null &&
      primaryGpu.temperature_celsius >= 88
    ) {
      alerts.push(
        `显卡温度偏高（${primaryGpu.temperature_celsius.toFixed(0)}°C）`
      );
    }
    if (vramPct != null && vramPct >= 92) {
      alerts.push(`独立显存接近耗尽（已用 ${vramPct}%）`);
    }
    if (systemHealth?.memory_pressure === "critical") {
      alerts.push(`内存压力偏高（${memPct}%）`);
    }
    if (disks.length > 0) {
      for (const d of disks) {
        if (d.used_percent >= 90) {
          const title = d.label ? `${d.label} (${d.mount})` : d.mount;
          alerts.push(`${title} 可用空间不足（已用 ${d.used_percent}%）`);
        }
      }
    } else if (diskPct >= 90) {
      alerts.push(`系统盘可用空间不足（已用 ${diskPct}%）`);
    }
    return alerts;
  }, [
    cpuPct,
    memPct,
    diskPct,
    disks,
    vramPct,
    primaryGpu?.temperature_celsius,
    systemHealth?.memory_pressure,
  ]);

  // Weekly chart scale (at least 1 hour so zero-state stays clean)
  const weeklyMaxSecs = Math.max(
    3600,
    ...activity.weekly_days.map((d) => d.total_seconds)
  );
  const avgPct = Math.min(
    96,
    Math.round((activity.daily_average_seconds / weeklyMaxSecs) * 100)
  );

  const rest = activity.rest_reminder;

  const formatRate = (bps?: number | null) => {
    if (bps == null) return "--";
    if (bps < 1024) return `${bps} B/s`;
    if (bps < 1024 * 1024) return `${(bps / 1024).toFixed(0)} KB/s`;
    return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`;
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedTabs
          id="workbench-mode-tabs"
          value={workbenchMode}
          onChange={(v) =>
            setWorkbenchMode(v as "overview" | "cleaner" | "maintenance")
          }
          options={[
            { id: "overview", label: "设备概览" },
            { id: "cleaner", label: "储存清理" },
            { id: "maintenance", label: "系统维护" },
          ]}
        />
        <div className="flex items-center gap-2">
          {shortcutStatus?.supported && (
            <button
              type="button"
              disabled={shortcutBusy}
              onClick={() => void handleQuickCreateShortcut()}
              title={
                shortcutStatus.exists
                  ? "桌面快捷方式已创建，点击前往管理"
                  : "在桌面创建创作工具箱 v2 快捷方式"
              }
              className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
            >
              {shortcutStatus.exists ? (
                <CheckCircle2
                  className="h-3.5 w-3.5 text-[var(--apple-green)]"
                  strokeWidth={2}
                />
              ) : (
                <ExternalLink
                  className="h-3.5 w-3.5 text-[var(--apple-blue)]"
                  strokeWidth={1.9}
                />
              )}
              <span>
                {shortcutBusy
                  ? "创建中..."
                  : shortcutStatus.exists
                    ? "已在桌面"
                    : "添加到桌面"}
              </span>
            </button>
          )}
          <button
            type="button"
            onClick={onToggleTelemetryHud}
            className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
          >
            <Activity className="h-3.5 w-3.5 text-[var(--apple-green)]" strokeWidth={1.9} />
            <span>桌面悬浮监测</span>
          </button>
        </div>
      </div>

      {workbenchMode === "cleaner" ? (
        <Suspense
          fallback={
            <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
              正在载入储存清理模块…
            </div>
          }
        >
          <StorageCleanerView
            systemHealth={systemHealth}
            onRefreshSystem={onRefreshSystem}
            onNotify={onNotify}
          />
        </Suspense>
      ) : workbenchMode === "maintenance" ? (
        <Suspense
          fallback={
            <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
              正在载入系统维护模块…
            </div>
          }
        >
          <SystemMaintenanceView
            platform={systemHealth?.platform}
            onNotify={onNotify}
          />
        </Suspense>
      ) : (
        <>
      {healthAlerts.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-[14px] border border-[rgba(255,149,0,0.3)] bg-[var(--apple-orange-soft)] px-4 py-2.5 text-[12.5px] text-[var(--ink-primary)]">
          <div className="flex items-center gap-2">
            <AlertTriangle className="h-4 w-4 shrink-0 text-[var(--apple-orange)]" />
            <span>系统健康提醒：{healthAlerts.join(" · ")}</span>
          </div>
          {diskPct >= 90 && (
            <button
              type="button"
              onClick={() => setWorkbenchMode("cleaner")}
              className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
            >
              前往储存清理
            </button>
          )}
        </div>
      )}
      {/* 1. Device Status Telemetry Dashboard */}
      <section aria-label="设备状态" className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <div className="flex items-center gap-2">
            <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
              设备状态
            </h2>
            {systemHealth?.chip_name && (
              <span className="text-[11.5px] text-[var(--ink-muted)]">
                {systemHealth.chip_name}
                {systemHealth.perf_cores && systemHealth.eff_cores
                  ? ` · ${systemHealth.perf_cores}P + ${systemHealth.eff_cores}E`
                  : ""}
                {gpuArch === "unified" && primaryGpu?.core_count
                  ? ` · ${primaryGpu.core_count} 核 GPU · 统一内存`
                  : gpuArch === "unified"
                    ? " · 统一内存"
                    : hasDiscreteGpu
                      ? " · CPU / GPU 独立监测"
                      : ""}
              </span>
            )}
          </div>
          <button
            type="button"
            onClick={onRefreshSystem}
            disabled={systemLoading}
            className="inline-flex items-center gap-1 text-[11.5px] text-[var(--ink-muted)] transition-colors hover:text-[var(--ink-primary)]"
          >
            <RefreshCw
              className={`h-3 w-3 ${systemLoading ? "animate-spin" : ""}`}
              strokeWidth={1.9}
            />
            <span>刷新</span>
          </button>
        </div>

        <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
          {/* CPU */}
          <div className="apple-group-padded p-3.5">
            <div className="flex items-center justify-between">
              <span className="text-[11.5px] text-[var(--ink-secondary)]">处理器</span>
              <AppleIconBadge icon={Cpu} tone="blue" size="sm" />
            </div>
            <p className="tabular-nums mt-2 text-[20px] font-semibold tracking-tight text-[var(--ink-primary)]">
              {systemHealth?.cpu_usage_percent != null
                ? `${systemHealth.cpu_usage_percent}%`
                : "--"}
            </p>
            <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
              <div
                className="h-full rounded-full bg-[var(--apple-blue)] transition-all duration-300"
                style={{ width: `${Math.min(100, cpuPct)}%` }}
              />
            </div>
            <p className="tabular-nums mt-1.5 truncate text-[11px] text-[var(--ink-muted)]">
              {systemHealth
                ? systemHealth.load_avg_1m != null
                  ? `${systemHealth.cpu_cores} 核 · 负载 ${systemHealth.load_avg_1m.toFixed(2)}`
                  : `${systemHealth.cpu_cores} 线程 · 独立 CPU`
                : "等待采集"}
            </p>
          </div>

          {/* Memory */}
          <div className="apple-group-padded p-3.5">
            <div className="flex items-center justify-between">
              <span className="text-[11.5px] text-[var(--ink-secondary)]">
                {gpuArch === "unified" ? "统一内存" : "系统内存"}
              </span>
              <AppleIconBadge icon={Activity} tone="indigo" size="sm" />
            </div>
            <p className="tabular-nums mt-2 text-[20px] font-semibold tracking-tight text-[var(--ink-primary)]">
              {systemHealth?.memory_used_percent != null
                ? `${systemHealth.memory_used_percent}%`
                : "--"}
            </p>
            <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
              <div
                className="h-full rounded-full transition-all duration-300"
                style={{
                  width: `${Math.min(100, memPct)}%`,
                  background:
                    systemHealth?.memory_pressure === "critical"
                      ? "var(--apple-red)"
                      : memPct >= 80
                        ? "var(--apple-orange)"
                        : "var(--apple-blue)",
                }}
              />
            </div>
            <p className="tabular-nums mt-1.5 truncate text-[11px] text-[var(--ink-muted)]">
              {systemHealth?.memory_total_bytes
                ? `${formatBytesGB(systemHealth.memory_used_bytes)} / ${formatBytesGB(
                    systemHealth.memory_total_bytes
                  )}`
                : "等待采集"}
            </p>
          </div>

          {/* Storage */}
          <div className="apple-group-padded p-3.5">
            <div className="flex items-center justify-between">
              <span className="text-[11.5px] text-[var(--ink-secondary)]">
                {disks.length > 1
                  ? `全部磁盘 (${disks.length})`
                  : systemHealth?.disk_mount && systemHealth.platform === "windows"
                    ? `储存 (${systemHealth.disk_mount})`
                    : "储存空间"}
              </span>
              <button
                type="button"
                onClick={() => setWorkbenchMode("cleaner")}
                className="inline-flex items-center gap-0.5 text-[11px] font-medium text-[var(--apple-blue-ink)] hover:underline"
              >
                <Trash2 className="h-3 w-3" strokeWidth={1.9} />
                <span>清理</span>
              </button>
            </div>
            <p className="tabular-nums mt-2 text-[20px] font-semibold tracking-tight text-[var(--ink-primary)]">
              {disks.length > 1
                ? formatBytesGB(totalAvailableAllDisks)
                : systemHealth?.disk_available_bytes != null
                  ? formatBytesGB(systemHealth.disk_available_bytes)
                  : "--"}
            </p>
            <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
              <div
                className="h-full rounded-full transition-all duration-300"
                style={{
                  width: `${Math.min(100, disks.length > 1 ? allDisksUsedPct : diskPct)}%`,
                  background:
                    (disks.length > 1 ? allDisksUsedPct : diskPct) >= 85
                      ? "var(--apple-orange)"
                      : "#30B0C7",
                }}
              />
            </div>
            <p className="tabular-nums mt-1.5 truncate text-[11px] text-[var(--ink-muted)]">
              {disks.length > 1
                ? `总可用 / ${formatBytesGB(totalCapacityAllDisks)} · 已用 ${allDisksUsedPct}%`
                : systemHealth?.disk_used_percent != null
                  ? `可用 · 已用 ${systemHealth.disk_used_percent}%`
                  : "等待采集"}
            </p>
          </div>

          {/* Power & Battery */}
          <div className="apple-group-padded p-3.5">
            <div className="flex items-center justify-between">
              <span className="text-[11.5px] text-[var(--ink-secondary)]">电量与电源</span>
              <AppleIconBadge
                icon={
                  systemHealth?.power_source === "ac" ? Zap : BatteryCharging
                }
                tone={pwr.tone}
                size="sm"
              />
            </div>
            <p className="tabular-nums mt-2 text-[20px] font-semibold tracking-tight text-[var(--ink-primary)]">
              {pwr.headline}
            </p>
            <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
              <div
                className="h-full rounded-full transition-all duration-300"
                style={{
                  width: `${systemHealth?.battery_percent ?? 100}%`,
                  background:
                    pwr.tone === "orange"
                      ? "var(--apple-orange)"
                      : "var(--apple-green)",
                }}
              />
            </div>
            <p className="mt-1.5 truncate text-[11px] text-[var(--ink-muted)]">
              {pwr.detail}
              {systemHealth?.adapter_watts ? ` · ${systemHealth.adapter_watts}W` : ""}
            </p>
          </div>
        </div>

        {/* Dedicated Discrete GPU Telemetry Card (Windows / Dual-GPU Workstations) */}
        {hasDiscreteGpu && primaryGpu && (
          <div className="apple-group-padded space-y-3 p-3.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex min-w-0 items-center gap-2.5">
                <AppleIconBadge icon={Monitor} tone="orange" size="sm" />
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate text-[13px] font-semibold text-[var(--ink-primary)]">
                      {primaryGpu.name}
                    </span>
                    <span className="rounded-full bg-[var(--apple-orange-soft)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--apple-orange)]">
                      {gpuArch === "hybrid"
                        ? "独显 + 核显 · 已锁定独显"
                        : "独立显卡"}
                    </span>
                  </div>
                  <p className="truncate text-[11px] text-[var(--ink-muted)]">
                    {[
                      `${primaryGpu.vendor} 独立 GPU`,
                      primaryGpu.driver_version
                        ? `驱动 ${primaryGpu.driver_version}`
                        : null,
                      secondaryGpus.length > 0
                        ? `核显：${secondaryGpus.map((g) => g.name).join(" / ")}`
                        : null,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </p>
                </div>
              </div>
              {primaryGpu.temperature_celsius != null && (
                <span className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-pill-search)] px-2.5 py-1 text-[11.5px] font-medium tabular-nums text-[var(--ink-secondary)]">
                  <Thermometer className="h-3.5 w-3.5 text-[var(--apple-orange)]" />
                  <span>{primaryGpu.temperature_celsius.toFixed(0)}°C</span>
                </span>
              )}
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <div className="flex items-baseline justify-between text-[11.5px]">
                  <span className="text-[var(--ink-secondary)]">GPU 计算负载</span>
                  <span className="tabular-nums font-semibold text-[var(--ink-primary)]">
                    {primaryGpu.usage_percent != null
                      ? `${primaryGpu.usage_percent}%`
                      : "硬件已识别"}
                  </span>
                </div>
                <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
                  <div
                    className="h-full rounded-full transition-all duration-300"
                    style={{
                      width: `${Math.min(100, primaryGpu.usage_percent ?? 0)}%`,
                      background:
                        (primaryGpu.usage_percent ?? 0) >= 85
                          ? "var(--apple-red)"
                          : "var(--apple-orange)",
                    }}
                  />
                </div>
                <p className="mt-1 text-[10.5px] text-[var(--ink-muted)]">
                  {primaryGpu.usage_percent != null
                    ? "与 CPU 独立采样，互不混淆"
                    : "当前驱动仅上报静态显存，实时负载需 NVIDIA SMI 支持"}
                </p>
              </div>

              <div>
                <div className="flex items-baseline justify-between text-[11.5px]">
                  <span className="text-[var(--ink-secondary)]">独立显存（VRAM）</span>
                  <span className="tabular-nums font-semibold text-[var(--ink-primary)]">
                    {primaryGpu.vram_used_bytes != null &&
                    primaryGpu.vram_total_bytes != null
                      ? `${formatBytesGB(primaryGpu.vram_used_bytes)} / ${formatBytesGB(primaryGpu.vram_total_bytes)}`
                      : primaryGpu.vram_total_bytes != null
                        ? `${formatBytesGB(primaryGpu.vram_total_bytes)} 专用显存`
                        : "--"}
                  </span>
                </div>
                <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
                  <div
                    className="h-full rounded-full transition-all duration-300"
                    style={{
                      width: `${vramPct ?? 0}%`,
                      background:
                        (vramPct ?? 0) >= 90
                          ? "var(--apple-red)"
                          : (vramPct ?? 0) >= 75
                            ? "var(--apple-orange)"
                            : "var(--apple-indigo)",
                    }}
                  />
                </div>
                <p className="mt-1 text-[10.5px] text-[var(--ink-muted)]">
                  {vramPct != null
                    ? `已占用 ${vramPct}% · 与上方系统内存独立统计`
                    : "64 位注册表/驱动显存识别，突破 4 GB WMI 上限"}
                </p>
              </div>
            </div>
          </div>
        )}

        {/* Multi-Disk / Volume Breakdown Strip (when multiple drives/partitions are present) */}
        {disks.length > 1 && (
          <div className="apple-group-padded space-y-2.5 p-3.5">
            <div className="flex items-center justify-between">
              <span className="inline-flex items-center gap-1.5 text-[12px] font-semibold text-[var(--ink-secondary)]">
                <HardDrive className="h-3.5 w-3.5 text-[#30B0C7]" strokeWidth={1.9} />
                <span>全部硬盘与分区（{disks.length}）</span>
              </span>
              <span className="tabular-nums text-[11px] text-[var(--ink-muted)]">
                总计 {formatBytesGB(totalCapacityAllDisks)} · 总可用{" "}
                {formatBytesGB(totalAvailableAllDisks)}
              </span>
            </div>
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
              {disks.map((d) => {
                const displayName =
                  d.label && d.label !== d.mount
                    ? `${d.label} (${d.mount})`
                    : d.mount;
                return (
                  <div
                    key={d.mount}
                    className="rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-canvas)] px-3 py-2.5"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate text-[12px] font-medium text-[var(--ink-primary)]">
                        {displayName}
                      </span>
                      <span className="shrink-0 rounded-full bg-[var(--bg-pill-search)] px-1.5 py-0.5 text-[10px] text-[var(--ink-muted)]">
                        {d.is_system ? "系统盘" : d.removable ? "外置盘" : "数据盘"}
                      </span>
                    </div>
                    <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
                      <div
                        className="h-full rounded-full transition-all duration-300"
                        style={{
                          width: `${Math.min(100, d.used_percent)}%`,
                          background:
                            d.used_percent >= 92
                              ? "var(--apple-red)"
                              : d.used_percent >= 85
                                ? "var(--apple-orange)"
                                : "#30B0C7",
                        }}
                      />
                    </div>
                    <div className="mt-1.5 flex items-center justify-between text-[11px] tabular-nums text-[var(--ink-muted)]">
                      <span>可用 {formatBytesGB(d.available_bytes)}</span>
                      <span>
                        {formatBytesGB(d.total_bytes)} · {d.used_percent}%
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        )}

        {/* Extended Hardware Sensor Strip (Stats-inspired: Memory Composition, Battery Health, Network & Top Processes) */}
        {systemHealth && (
          <div className="apple-group">
            <div className="apple-row flex-wrap justify-between gap-3 text-[12px]">
              <div className="flex flex-wrap items-center gap-3 tabular-nums text-[var(--ink-secondary)]">
                {systemHealth.memory_active_bytes != null ||
                systemHealth.memory_wired_bytes != null ||
                systemHealth.memory_compressed_bytes != null ? (
                  <>
                    <span>
                      活跃 {formatBytesGB(systemHealth.memory_active_bytes)}
                    </span>
                    <span>
                      联动 {formatBytesGB(systemHealth.memory_wired_bytes)}
                    </span>
                    <span>
                      压缩 {formatBytesGB(systemHealth.memory_compressed_bytes)}
                    </span>
                  </>
                ) : (
                  <span>
                    可用内存 {formatBytesGB(systemHealth.memory_available_bytes)}
                  </span>
                )}
                <span>
                  {systemHealth.platform === "windows" ? "页面文件" : "交换区"}{" "}
                  {formatBytesGB(systemHealth.swap_used_bytes)}
                </span>
                {!hasDiscreteGpu && primaryGpu && (
                  <span className="text-[var(--ink-muted)]">
                    图形处理器：{primaryGpu.name}
                    {primaryGpu.core_count ? `（${primaryGpu.core_count} 核）` : ""}
                  </span>
                )}
              </div>
              <div className="flex flex-wrap items-center gap-3 tabular-nums text-[var(--ink-secondary)]">
                <span className="inline-flex items-center gap-1">
                  <Wifi className="h-3.5 w-3.5 text-[var(--apple-blue)]" />
                  <span>
                    ↓ {formatRate(systemHealth.net_rx_bytes_per_sec)} · ↑{" "}
                    {formatRate(systemHealth.net_tx_bytes_per_sec)}
                  </span>
                </span>
                {(systemHealth.battery_health_percent != null ||
                  systemHealth.battery_cycle_count != null ||
                  systemHealth.battery_temp_celsius != null) && (
                  <span className="inline-flex items-center gap-1 text-[var(--ink-muted)]">
                    <Thermometer className="h-3.5 w-3.5" />
                    <span>
                      {[
                        systemHealth.battery_health_percent != null
                          ? `健康 ${systemHealth.battery_health_percent}%`
                          : null,
                        systemHealth.battery_cycle_count != null
                          ? `${systemHealth.battery_cycle_count} 循环`
                          : null,
                        systemHealth.battery_temp_celsius != null
                          ? `${systemHealth.battery_temp_celsius.toFixed(1)}°C`
                          : null,
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </span>
                  </span>
                )}
              </div>
            </div>

            {systemHealth.top_processes && systemHealth.top_processes.length > 0 && (
              <div className="apple-row flex-wrap justify-between gap-2 text-[11.5px]">
                <span className="text-[var(--ink-muted)]">高负载进程</span>
                <div className="flex flex-wrap items-center gap-2">
                  {systemHealth.top_processes.slice(0, 4).map((proc) => (
                    <span
                      key={proc.name}
                      className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 tabular-nums ${
                        proc.is_creative
                          ? "bg-[var(--apple-blue-soft)] text-[var(--apple-blue-ink)] font-medium"
                          : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)]"
                      }`}
                    >
                      <span className="max-w-[120px] truncate">{proc.name}</span>
                      <span>{proc.cpu_percent.toFixed(1)}%</span>
                    </span>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}
      </section>

      {/* 2. Creative Software Activity & Designer Rest Reminder (macOS Screen Time Style) */}
      <section aria-label="创作时长与休息提醒" className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            创作时长与休息提醒
          </h2>
          <span className="tabular-nums text-[11px] text-[var(--ink-muted)]">
            {activity.running_apps.length > 0
              ? `运行中：${activity.running_apps
                  .map((a) => a.display_name)
                  .slice(0, 3)
                  .join(" · ")}`
              : "持续监测创作软件活动"}
          </span>
        </div>

        {/* Rest Reminder Alert Banner when threshold reached */}
        {rest.should_remind && (
          <div
            role="status"
            className="flex flex-wrap items-center justify-between gap-3 rounded-[14px] border border-[var(--apple-orange-border)] bg-[var(--apple-orange-soft)] px-4 py-3"
          >
            <div className="flex items-center gap-2.5 text-[13px] font-medium text-[var(--apple-orange)]">
              <Coffee className="h-4 w-4 shrink-0" strokeWidth={2} />
              <span>
                已连续创作 {rest.continuous_minutes} 分钟，建议短暂离屏休息并活动颈肩
              </span>
            </div>
            <button
              type="button"
              onClick={onRecordRestBreak}
              className="apple-btn apple-btn-primary h-7 px-3 text-[12px]"
            >
              已完成休息
            </button>
          </div>
        )}

        {/* Screen Time Chart Card */}
        <div className="apple-group-padded space-y-4 p-4">
          <div className="flex flex-wrap items-baseline justify-between gap-3">
            <div>
              <p className="text-[11.5px] font-medium text-[var(--ink-secondary)]">
                今日使用时间
              </p>
              <p className="tabular-nums mt-0.5 text-[28px] leading-tight font-semibold tracking-[-0.025em] text-[var(--ink-primary)]">
                {formatDurationChinese(activity.today_total_seconds)}
              </p>
            </div>
            <div className="text-right">
              <p className="text-[11.5px] text-[var(--ink-muted)]">本周日均</p>
              <p className="tabular-nums text-[13.5px] font-medium text-[var(--ink-secondary)]">
                {formatDurationChinese(activity.daily_average_seconds)}
              </p>
            </div>
          </div>

          {/* 7-Day Weekly Chart with Dashed Green Average Line */}
          <div className="relative pt-1">
            <div className="relative flex h-[76px] items-end gap-2 border-y border-[var(--divider)] px-2 pt-2 pb-1">
              {activity.daily_average_seconds > 0 && (
                <div
                  className="pointer-events-none absolute right-0 left-0 flex items-center"
                  style={{ bottom: `${avgPct}%` }}
                >
                  <div className="w-full border-t border-dashed border-[var(--apple-green)]/70" />
                  <span className="ml-1 shrink-0 text-[10px] font-medium text-[var(--apple-green)]">
                    平均
                  </span>
                </div>
              )}
              {activity.weekly_days.map((day, idx) => {
                const heightPct =
                  day.total_seconds > 0
                    ? Math.max(
                        8,
                        Math.round((day.total_seconds / weeklyMaxSecs) * 100)
                      )
                    : 0;
                return (
                  <div
                    key={`${day.weekday_label}-${idx}`}
                    title={`${day.date || day.weekday_label} · ${formatDurationChinese(
                      day.total_seconds
                    )}`}
                    className="flex h-full flex-1 flex-col items-center justify-end"
                  >
                    <div
                      className={`w-full max-w-[34px] rounded-t-[4px] transition-all duration-300 ${
                        day.is_today
                          ? "bg-[var(--apple-blue)]"
                          : "bg-[var(--ink-muted)]/35"
                      }`}
                      style={{ height: `${heightPct}%` }}
                    />
                  </div>
                );
              })}
            </div>
            <div className="mt-1 flex gap-2 px-2">
              {activity.weekly_days.map((day, idx) => (
                <span
                  key={`lbl-${day.weekday_label}-${idx}`}
                  className={`flex-1 text-center text-[10.5px] ${
                    day.is_today
                      ? "font-semibold text-[var(--apple-blue-ink)]"
                      : "text-[var(--ink-muted)]"
                  }`}
                >
                  {day.weekday_label}
                </span>
              ))}
            </div>
          </div>

          {/* 24-Hour Stacked Hourly Chart */}
          <div>
            <div className="flex h-[54px] items-end gap-[3px] border-b border-[var(--divider)] px-1 pb-1">
              {activity.hourly_buckets.map((b) => {
                const designH = Math.round((b.design_minutes / 60) * 100);
                const mediaH = Math.round((b.media_minutes / 60) * 100);
                const aiH = Math.round((b.ai_minutes / 60) * 100);
                return (
                  <div
                    key={b.hour}
                    title={`${b.hour}时 · ${b.total_minutes} 分钟`}
                    className="flex h-full flex-1 flex-col justify-end overflow-hidden rounded-t-[2.5px] bg-[var(--bg-pill-search)]/50"
                  >
                    {b.media_minutes > 0 && (
                      <div
                        style={{
                          height: `${Math.max(4, mediaH)}%`,
                          background: CATEGORY_COLOR.media,
                        }}
                      />
                    )}
                    {b.ai_minutes > 0 && (
                      <div
                        style={{
                          height: `${Math.max(4, aiH)}%`,
                          background: CATEGORY_COLOR.ai,
                        }}
                      />
                    )}
                    {b.design_minutes > 0 && (
                      <div
                        style={{
                          height: `${Math.max(4, designH)}%`,
                          background: CATEGORY_COLOR.design,
                        }}
                      />
                    )}
                  </div>
                );
              })}
            </div>
            <div className="mt-1 flex justify-between px-1 text-[10px] text-[var(--ink-muted)]">
              <span>0时</span>
              <span>6时</span>
              <span>12时</span>
              <span>18时</span>
              <span>24时</span>
            </div>
          </div>

          {/* Category Breakdown Row */}
          <div className="grid grid-cols-3 gap-3 border-t border-[var(--divider)] pt-3">
            {(
              [
                ["design", activity.category_totals.design_seconds],
                ["media", activity.category_totals.media_seconds],
                ["ai", activity.category_totals.ai_seconds],
              ] as [CreativeCategory, number][]
            ).map(([cat, secs]) => (
              <div key={cat}>
                <div className="flex items-center gap-1.5 text-[11.5px] text-[var(--ink-secondary)]">
                  <span
                    className="h-2 w-2 rounded-[2px]"
                    style={{ background: CATEGORY_COLOR[cat] }}
                  />
                  <span>{CATEGORY_LABEL[cat]}</span>
                </div>
                <p className="tabular-nums mt-0.5 text-[13px] font-medium text-[var(--ink-primary)]">
                  {formatDurationChinese(secs)}
                </p>
              </div>
            ))}
          </div>
        </div>

        {/* Rest Reminder Settings + Per-App Usage Grouped List */}
        <div className="apple-group">
          <div className="apple-row flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <AppleIconBadge icon={Hourglass} tone="purple" size="md" />
              <div>
                <p className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                  休息提醒
                </p>
                <p className="tabular-nums text-[11.5px] text-[var(--ink-muted)]">
                  已连续 {rest.continuous_minutes} / {rest.interval_minutes} 分钟
                </p>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2.5">
              <div className="relative inline-flex items-center">
                <select
                  aria-label="提醒间隔"
                  value={rest.interval_minutes}
                  onChange={(e) =>
                    onSaveRestSettings(rest.enabled, Number(e.target.value))
                  }
                  className="apple-select h-7 pr-6 pl-2.5 text-[12px]"
                >
                  <option value={25}>每 25 分钟</option>
                  <option value={45}>每 45 分钟</option>
                  <option value={60}>每 60 分钟</option>
                  <option value={90}>每 90 分钟</option>
                </select>
                <ChevronsUpDown
                  className="pointer-events-none absolute right-1.5 h-3 w-3 text-[var(--ink-muted)]"
                  strokeWidth={2}
                />
              </div>

              <button
                type="button"
                onClick={onRecordRestBreak}
                className="apple-btn apple-btn-secondary h-7 px-2.5 text-[12px]"
              >
                记录休息
              </button>

              <AppleSwitch
                checked={rest.enabled}
                onChange={(next) => onSaveRestSettings(next, rest.interval_minutes)}
                aria-label="启用休息提醒"
              />
            </div>
          </div>

          {activity.app_usages.slice(0, 5).map((app) => (
            <div key={app.app_id} className="apple-row justify-between py-2.5">
              <div className="flex min-w-0 items-center gap-2.5">
                <span
                  className="h-2.5 w-2.5 shrink-0 rounded-full"
                  style={{ background: CATEGORY_COLOR[app.category] }}
                />
                <span className="truncate text-[13px] font-medium text-[var(--ink-primary)]">
                  {app.display_name}
                </span>
                {app.is_running && (
                  <span className="rounded-full bg-[var(--apple-green-soft)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--apple-green)]">
                    运行中
                  </span>
                )}
              </div>
              <span className="tabular-nums shrink-0 text-[12.5px] text-[var(--ink-secondary)]">
                {formatDurationChinese(app.seconds)}
              </span>
            </div>
          ))}
        </div>
      </section>

      {/* 3. Smart File Dropzone */}
      <section
        aria-label="文件处理入口"
        className={`apple-group-padded p-5 transition-all ${
          droppedFiles.length > 0 ? "ring-1.5 ring-[var(--apple-blue-border)]" : ""
        }`}
      >
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <AppleIconBadge icon={FileUp} tone="blue" size="lg" />
            <div>
              <h2 className="text-[15px] font-semibold tracking-[-0.015em] text-[var(--ink-primary)]">
                {droppedFiles.length > 0
                  ? `已载入 ${droppedFiles.length} 个文件`
                  : "拖入文件开始处理"}
              </h2>
              {droppedFiles.length > 0 && matchedPlugins.length > 0 && (
                <p className="mt-0.5 text-[12px] text-[var(--apple-blue-ink)]">
                  匹配 {matchedPlugins.length} 个可用插件
                </p>
              )}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {droppedFiles.length > 0 &&
              matchedPlugins.slice(0, 2).map((rec) => (
                <button
                  key={rec.manifest.id}
                  type="button"
                  onClick={() => onOpenPlugin(rec.manifest.id, droppedFiles)}
                  className="apple-btn apple-btn-primary h-8 px-3.5 text-[12.5px]"
                >
                  <span>{rec.manifest.name}</span>
                  <ArrowRight className="h-3.5 w-3.5" strokeWidth={2} />
                </button>
              ))}
            <button
              type="button"
              onClick={handlePickFiles}
              className={`apple-btn h-8 px-3.5 text-[12.5px] ${
                droppedFiles.length > 0 && matchedPlugins.length > 0
                  ? "apple-btn-secondary"
                  : "apple-btn-primary"
              }`}
            >
              选择文件
            </button>
            {droppedFiles.length > 0 && (
              <button
                type="button"
                onClick={() => onSetDroppedFiles([])}
                aria-label="清空文件"
                className="apple-btn apple-btn-ghost h-8 w-8 p-0"
              >
                <X className="h-4 w-4" strokeWidth={1.8} />
              </button>
            )}
          </div>
        </div>

        {droppedFiles.length > 0 && (
          <div className="mt-4 flex flex-wrap gap-1.5 border-t border-[var(--divider)] pt-3">
            {droppedFiles.slice(0, 8).map((file) => (
              <span
                key={file}
                title={file}
                className="max-w-[220px] truncate rounded-full bg-[var(--bg-group-elevated)] px-2.5 py-0.5 font-mono text-[11px] text-[var(--ink-secondary)] ring-1 ring-[var(--border-group)]"
              >
                {file.split(/[/\\]/).pop()}
              </span>
            ))}
            {droppedFiles.length > 8 && (
              <span className="tabular-nums rounded-full bg-[var(--bg-group-elevated)] px-2.5 py-0.5 text-[11px] text-[var(--ink-muted)]">
                +{droppedFiles.length - 8}
              </span>
            )}
          </div>
        )}
      </section>

      {/* 4. Enabled Plugins */}
      <section className="space-y-2">
        <div className="flex items-center justify-between gap-3 px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            已启用插件
          </h2>
          <div className="apple-search-pill flex h-[26px] w-[170px] items-center px-2.5">
            <Search
              className="mr-1.5 h-3 w-3 shrink-0 text-[var(--ink-muted)]"
              strokeWidth={2}
            />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="筛选"
              className="w-full bg-transparent text-[12px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none"
            />
          </div>
        </div>

        <div className="apple-group">
          {visiblePlugins.length === 0 ? (
            <div className="apple-row justify-between py-6">
              <span className="text-[13px] text-[var(--ink-muted)]">
                暂无已启用插件
              </span>
              <button
                type="button"
                onClick={() =>
                  onNavigate({ tab: "extensions", extensionsSub: "plugins" })
                }
                className="apple-btn apple-btn-secondary h-7 px-3 text-[12px]"
              >
                前往插件管理
              </button>
            </div>
          ) : (
            visiblePlugins.map((record) => {
              const isMatched = matchedPluginIds.has(record.manifest.id);
              return (
                <PluginCard
                  key={record.manifest.id}
                  record={record}
                  highlighted={isMatched}
                  onOpen={(id) =>
                    onOpenPlugin(id, isMatched ? droppedFiles : undefined)
                  }
                />
              );
            })
          )}
        </div>
      </section>

      {/* 5. Quick Domain Access */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          模块快捷入口
        </h2>
        <div className="apple-group">
          <button
            type="button"
            onClick={() => onNavigate({ tab: "design", designSub: "autosave" })}
            className="apple-row apple-row-interactive w-full text-left"
          >
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={PenTool} tone="pink" size="md" />
              <span className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                设计辅助
              </span>
            </span>
            <span className="flex items-center gap-1.5 text-[12.5px] text-[var(--ink-muted)]">
              <span className="tabular-nums">
                自动保存 · {autosaveTrackedCount} 份文档
              </span>
              <ChevronRight className="h-4 w-4" strokeWidth={2} />
            </span>
          </button>

          <button
            type="button"
            onClick={() => onNavigate({ tab: "ai", aiSub: "launcher" })}
            className="apple-row apple-row-interactive w-full text-left"
          >
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={Sparkles} tone="indigo" size="md" />
              <span className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                AI 效率
              </span>
            </span>
            <span className="flex items-center gap-1.5 text-[12.5px] text-[var(--ink-muted)]">
              <span className="tabular-nums">{savedProfileCount} 项启动配置</span>
              <ChevronRight className="h-4 w-4" strokeWidth={2} />
            </span>
          </button>

          <button
            type="button"
            onClick={() => onNavigate({ tab: "external" })}
            className="apple-row apple-row-interactive w-full text-left"
          >
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={Box} tone="teal" size="md" />
              <span className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                外部工具
              </span>
            </span>
            <span className="flex items-center gap-1.5 text-[12.5px] text-[var(--ink-muted)]">
              <span className="tabular-nums">
                {externalInstalledCount} / {externalTotalCount} 就绪
              </span>
              <ChevronRight className="h-4 w-4" strokeWidth={2} />
            </span>
          </button>

          <button
            type="button"
            onClick={() =>
              onNavigate({ tab: "extensions", extensionsSub: "runtimes" })
            }
            className="apple-row apple-row-interactive w-full text-left"
          >
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={Layers} tone="graphite" size="md" />
              <span className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                扩展与引擎
              </span>
            </span>
            <span className="flex items-center gap-1.5 text-[12.5px] text-[var(--ink-muted)]">
              <span className="tabular-nums">
                {runtimesReadyCount} / {runtimesTotalCount} 引擎就绪
              </span>
              <ChevronRight className="h-4 w-4" strokeWidth={2} />
            </span>
          </button>
        </div>
      </section>
        </>
      )}
    </div>
  );
}
