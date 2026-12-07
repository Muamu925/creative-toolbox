import {
  Activity,
  BatteryCharging,
  ChevronDown,
  ChevronUp,
  Coffee,
  Cpu,
  HardDrive,
  MemoryStick,
  Monitor,
  Pin,
  PinOff,
  Thermometer,
  Wifi,
  X,
} from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import {
  hideCurrentWindow,
  setCurrentWindowAlwaysOnTop,
} from "../../lib/assistant";
import {
  getActivityDashboard,
  getSystemHealth,
  recordRestBreak,
  type ActivityDashboardSnapshot,
  type SystemHealthSnapshot,
} from "../../lib/system";
import { useThemeMode } from "../../lib/theme";

function formatRate(bytesPerSec?: number | null): string {
  if (bytesPerSec == null) return "—";
  if (bytesPerSec < 1024) return `${bytesPerSec} B/s`;
  if (bytesPerSec < 1024 * 1024) return `${(bytesPerSec / 1024).toFixed(0)} KB/s`;
  return `${(bytesPerSec / (1024 * 1024)).toFixed(1)} MB/s`;
}

function formatGb(bytes?: number | null): string {
  if (bytes == null) return "—";
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

function pressureColor(pressure?: string): string {
  if (pressure === "critical") return "text-[var(--apple-red)]";
  if (pressure === "warn") return "text-[var(--apple-orange)]";
  return "text-[var(--apple-green)]";
}

export function FloatingTelemetryHud() {
  useThemeMode();
  const [health, setHealth] = useState<SystemHealthSnapshot | null>(null);
  const [activity, setActivity] = useState<ActivityDashboardSnapshot | null>(null);
  const [expanded, setExpanded] = useState(true);
  const [pinned, setPinned] = useState(true);

  useEffect(() => {
    let active = true;
    const poll = async () => {
      try {
        const [h, a] = await Promise.all([
          getSystemHealth(),
          getActivityDashboard(),
        ]);
        if (active) {
          setHealth(h);
          setActivity(a);
        }
      } catch {
        // ignore transient poll errors
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 3000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, []);

  const handleTogglePin = async () => {
    const next = !pinned;
    setPinned(next);
    await setCurrentWindowAlwaysOnTop(next).catch(() => {});
  };

  const handleQuickRest = async () => {
    try {
      const next = await recordRestBreak();
      setActivity(next);
    } catch {
      // ignore
    }
  };

  const focusMinutes = activity?.rest_reminder.continuous_minutes ?? 0;
  const restDue = Boolean(activity?.rest_reminder.should_remind);
  const primaryGpu = health?.primary_gpu ?? null;
  const hasDiscreteGpu =
    Boolean(primaryGpu) &&
    (health?.gpu_architecture === "discrete" ||
      health?.gpu_architecture === "hybrid");
  const showGpuInPrimaryStrip =
    hasDiscreteGpu && health?.battery_percent == null;

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--ink-primary)] select-none">
      {/* Compact Draggable Glass Header */}
      <header
        data-tauri-drag-region
        className="flex h-[38px] shrink-0 items-center justify-between border-b border-[var(--divider)] px-3"
      >
        <div className="flex min-w-0 items-center gap-1.5">
          <Activity
            className="h-3.5 w-3.5 shrink-0 text-[var(--apple-green)]"
            strokeWidth={2}
          />
          <span className="truncate text-[12px] font-semibold text-[var(--ink-primary)]">
            {health?.chip_name ?? "设备监测"}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            onClick={() => setExpanded((e) => !e)}
            title={expanded ? "收起详情" : "展开详情"}
            className="flex h-6 w-6 items-center justify-center rounded-full text-[var(--ink-secondary)] hover:bg-[var(--bg-row-hover)]"
          >
            {expanded ? (
              <ChevronUp className="h-3.5 w-3.5" strokeWidth={1.9} />
            ) : (
              <ChevronDown className="h-3.5 w-3.5" strokeWidth={1.9} />
            )}
          </button>
          <button
            type="button"
            onClick={() => void handleTogglePin()}
            title={pinned ? "取消置顶" : "保持置顶"}
            className={`flex h-6 w-6 items-center justify-center rounded-full ${
              pinned
                ? "text-[var(--apple-blue)]"
                : "text-[var(--ink-secondary)] hover:bg-[var(--bg-row-hover)]"
            }`}
          >
            {pinned ? (
              <Pin className="h-3 w-3" strokeWidth={2} />
            ) : (
              <PinOff className="h-3 w-3" strokeWidth={2} />
            )}
          </button>
          <button
            type="button"
            onClick={() => void hideCurrentWindow()}
            title="隐藏悬浮监测"
            className="flex h-6 w-6 items-center justify-center rounded-full text-[var(--ink-secondary)] hover:bg-[var(--bg-row-hover)]"
          >
            <X className="h-3.5 w-3.5" strokeWidth={2} />
          </button>
        </div>
      </header>

      {/* Primary Live Metric Strip (Always Visible) */}
      <div className="grid grid-cols-4 gap-1.5 px-3 py-2.5">
        <div className="rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2 py-1.5">
          <div className="flex items-center gap-1 text-[10px] text-[var(--ink-muted)]">
            <Cpu className="h-3 w-3 text-[var(--apple-blue)]" />
            <span>CPU</span>
          </div>
          <p className="tabular-nums mt-0.5 text-[14px] font-semibold">
            {health?.cpu_usage_percent != null
              ? `${health.cpu_usage_percent}%`
              : "—"}
          </p>
        </div>

        <div className="rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2 py-1.5">
          <div className="flex items-center gap-1 text-[10px] text-[var(--ink-muted)]">
            <MemoryStick className="h-3 w-3 text-[var(--apple-indigo)]" />
            <span>内存</span>
          </div>
          <p
            className={`tabular-nums mt-0.5 text-[14px] font-semibold ${pressureColor(
              health?.memory_pressure
            )}`}
          >
            {health?.memory_used_percent != null
              ? `${health.memory_used_percent}%`
              : "—"}
          </p>
        </div>

        <div className="rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2 py-1.5">
          <div className="flex items-center gap-1 text-[10px] text-[var(--ink-muted)]">
            <HardDrive className="h-3 w-3 text-[var(--apple-teal)]" />
            <span>可用</span>
          </div>
          <p className="tabular-nums mt-0.5 text-[13px] font-semibold">
            {formatGb(health?.disk_available_bytes).replace(" GB", "G")}
          </p>
        </div>

        {showGpuInPrimaryStrip ? (
          <div
            className="rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2 py-1.5"
            title={primaryGpu?.name ?? "独立显卡"}
          >
            <div className="flex items-center gap-1 text-[10px] text-[var(--ink-muted)]">
              <Monitor className="h-3 w-3 text-[var(--apple-orange)]" />
              <span>GPU</span>
            </div>
            <p className="tabular-nums mt-0.5 text-[14px] font-semibold">
              {primaryGpu?.usage_percent != null
                ? `${primaryGpu.usage_percent}%`
                : primaryGpu?.vram_total_bytes != null
                  ? formatGb(primaryGpu.vram_total_bytes).replace(" GB", "G")
                  : "独显"}
            </p>
          </div>
        ) : (
          <div className="rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2 py-1.5">
            <div className="flex items-center gap-1 text-[10px] text-[var(--ink-muted)]">
              <BatteryCharging className="h-3 w-3 text-[var(--apple-green)]" />
              <span>电量</span>
            </div>
            <p className="tabular-nums mt-0.5 text-[14px] font-semibold">
              {health?.battery_percent != null ? `${health.battery_percent}%` : "AC"}
            </p>
          </div>
        )}
      </div>

      {/* Expandable Deep Telemetry & Focus Rest Row */}
      {expanded && (
        <motion.div
          initial={{ opacity: 0, y: -4 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ type: "spring", stiffness: 420, damping: 34 }}
          className="flex-1 space-y-2 overflow-y-auto px-3 pb-3"
        >
          {hasDiscreteGpu && primaryGpu && (
            <div className="flex items-center justify-between gap-2 rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2.5 py-2 text-[11px]">
              <span className="flex min-w-0 items-center gap-1.5 text-[var(--ink-primary)]">
                <Monitor className="h-3.5 w-3.5 shrink-0 text-[var(--apple-orange)]" />
                <span className="truncate font-medium">{primaryGpu.name}</span>
              </span>
              <span className="shrink-0 tabular-nums text-[var(--ink-muted)]">
                {[
                  primaryGpu.usage_percent != null
                    ? `${primaryGpu.usage_percent}%`
                    : null,
                  primaryGpu.vram_used_bytes != null &&
                  primaryGpu.vram_total_bytes != null
                    ? `${formatGb(primaryGpu.vram_used_bytes).replace(" GB", "")}/${formatGb(primaryGpu.vram_total_bytes)}`
                    : primaryGpu.vram_total_bytes != null
                      ? `显存 ${formatGb(primaryGpu.vram_total_bytes)}`
                      : null,
                  primaryGpu.temperature_celsius != null
                    ? `${primaryGpu.temperature_celsius.toFixed(0)}°C`
                    : null,
                ]
                  .filter(Boolean)
                  .join(" · ") || "独立显卡"}
              </span>
            </div>
          )}
          <div className="flex items-center justify-between rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2.5 py-2 text-[11px]">
            <span className="flex items-center gap-1.5 text-[var(--ink-secondary)]">
              <Wifi className="h-3.5 w-3.5 text-[var(--apple-blue)]" />
              <span className="tabular-nums">
                ↓ {formatRate(health?.net_rx_bytes_per_sec)} · ↑{" "}
                {formatRate(health?.net_tx_bytes_per_sec)}
              </span>
            </span>
            <span className="flex items-center gap-1 tabular-nums text-[var(--ink-muted)]">
              <Thermometer className="h-3 w-3" />
              <span>
                {health?.battery_temp_celsius != null
                  ? `${health.battery_temp_celsius.toFixed(1)}°C`
                  : health?.thermal_state === "normal"
                    ? "温控正常"
                    : "负载偏高"}
              </span>
            </span>
          </div>

          <div className="flex items-center justify-between rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2.5 py-2 text-[11px]">
            <div className="min-w-0">
              <span className="text-[var(--ink-secondary)]">
                连续专注{" "}
                <strong className="tabular-nums text-[var(--ink-primary)]">
                  {focusMinutes} 分钟
                </strong>
              </span>
              {restDue && (
                <span className="ml-1.5 rounded-full bg-[var(--apple-orange-soft)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--apple-orange)]">
                  建议休息
                </span>
              )}
            </div>
            <button
              type="button"
              onClick={() => void handleQuickRest()}
              className="apple-btn apple-btn-secondary h-6 px-2 text-[10.5px]"
            >
              <Coffee className="h-3 w-3" strokeWidth={1.9} />
              <span>记录休息</span>
            </button>
          </div>

          {health?.top_processes && health.top_processes.length > 0 && (
            <div className="rounded-[12px] border border-[var(--border-card)] bg-[var(--bg-card)] px-2.5 py-1.5">
              <div className="space-y-1">
                {health.top_processes.slice(0, 3).map((proc) => (
                  <div
                    key={proc.name}
                    className="flex items-center justify-between text-[11px]"
                  >
                    <span
                      className={`truncate ${
                        proc.is_creative
                          ? "font-semibold text-[var(--apple-blue-ink)]"
                          : "text-[var(--ink-secondary)]"
                      }`}
                    >
                      {proc.name}
                    </span>
                    <span className="shrink-0 tabular-nums text-[var(--ink-muted)]">
                      {proc.cpu_percent.toFixed(1)}% · {proc.memory_mb} MB
                    </span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </motion.div>
      )}
    </div>
  );
}
