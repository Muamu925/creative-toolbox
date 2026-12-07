import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "./tauri";

export type PowerSource = "ac" | "battery" | "unknown";
export type ChargingState =
  | "charging"
  | "discharging"
  | "charged"
  | "desktop"
  | "unknown";
export type CreativeCategory = "design" | "media" | "ai";

export interface DetectedCreativeApp {
  app_id: string;
  display_name: string;
  category: CreativeCategory;
}

export interface ProcessUsageEntry {
  name: string;
  cpu_percent: number;
  memory_mb: number;
  is_creative: boolean;
}

export type GpuKind =
  | "discrete"
  | "integrated"
  | "unified"
  | "virtual"
  | "unknown";

export interface GpuTelemetryEntry {
  name: string;
  vendor: string;
  kind: GpuKind;
  usage_percent?: number | null;
  vram_total_bytes?: number | null;
  vram_used_bytes?: number | null;
  temperature_celsius?: number | null;
  core_count?: number | null;
  driver_version?: string | null;
}

export interface DiskVolumeEntry {
  mount: string;
  label?: string | null;
  total_bytes: number;
  used_bytes: number;
  available_bytes: number;
  used_percent: number;
  is_system: boolean;
  removable: boolean;
}

export interface DesktopShortcutStatus {
  supported: boolean;
  exists: boolean;
  shortcut_path?: string | null;
  target_path?: string | null;
  platform: string;
  note?: string | null;
}

export interface SystemHealthSnapshot {
  platform: string;
  collected_at: string;
  chip_name?: string | null;
  machine_model?: string | null;
  cpu_cores: number;
  perf_cores?: number | null;
  eff_cores?: number | null;
  load_avg_1m?: number | null;
  load_avg_5m?: number | null;
  cpu_usage_percent?: number | null;
  gpu_architecture?: string;
  gpus?: GpuTelemetryEntry[];
  primary_gpu?: GpuTelemetryEntry | null;
  memory_total_bytes?: number | null;
  memory_used_bytes?: number | null;
  memory_available_bytes?: number | null;
  memory_used_percent?: number | null;
  memory_active_bytes?: number | null;
  memory_wired_bytes?: number | null;
  memory_compressed_bytes?: number | null;
  swap_total_bytes?: number | null;
  swap_used_bytes?: number | null;
  memory_pressure?: string;
  disk_mount: string;
  disk_total_bytes?: number | null;
  disk_used_bytes?: number | null;
  disk_available_bytes?: number | null;
  disk_used_percent?: number | null;
  disks?: DiskVolumeEntry[];
  battery_percent?: number | null;
  power_source: PowerSource;
  charging_state: ChargingState;
  battery_remaining_text?: string | null;
  battery_cycle_count?: number | null;
  battery_health_percent?: number | null;
  battery_temp_celsius?: number | null;
  adapter_watts?: number | null;
  thermal_state?: string;
  net_rx_bytes_per_sec?: number | null;
  net_tx_bytes_per_sec?: number | null;
  top_processes?: ProcessUsageEntry[];
  running_creative_apps: DetectedCreativeApp[];
  process_probe_limited: boolean;
}

export interface CategoryTotals {
  design_seconds: number;
  media_seconds: number;
  ai_seconds: number;
}

export interface WeeklyDayBar {
  date: string;
  weekday_label: string;
  design_seconds: number;
  media_seconds: number;
  ai_seconds: number;
  total_seconds: number;
  is_today: boolean;
}

export interface HourlyBucket {
  hour: number;
  design_minutes: number;
  media_minutes: number;
  ai_minutes: number;
  total_minutes: number;
}

export interface AppUsageView {
  app_id: string;
  display_name: string;
  category: CreativeCategory;
  seconds: number;
  sessions: number;
  is_running: boolean;
}

export interface RestReminderStatus {
  enabled: boolean;
  interval_minutes: number;
  continuous_minutes: number;
  remaining_minutes: number;
  should_remind: boolean;
  last_rest_at?: string | null;
}

export interface ActivityDashboardSnapshot {
  today_date: string;
  updated_at: string;
  today_total_seconds: number;
  daily_average_seconds: number;
  category_totals: CategoryTotals;
  weekly_days: WeeklyDayBar[];
  hourly_buckets: HourlyBucket[];
  app_usages: AppUsageView[];
  running_apps: DetectedCreativeApp[];
  rest_reminder: RestReminderStatus;
}

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (err) {
    if (err instanceof Error) throw err;
    if (err && typeof err === "object" && "message" in err) {
      throw new Error(String(err.message));
    }
    throw new Error(String(err));
  }
}

export function formatDurationChinese(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds));
  const totalMins = Math.floor(safe / 60);
  if (totalMins === 0) {
    return safe > 0 ? "< 1 分钟" : "0 分钟";
  }
  const hours = Math.floor(totalMins / 60);
  const mins = totalMins % 60;
  if (hours === 0) return `${mins} 分钟`;
  if (mins === 0) return `${hours} 小时`;
  return `${hours} 小时 ${mins} 分钟`;
}

export function formatBytesGB(bytes?: number | null): string {
  if (bytes == null || !Number.isFinite(bytes)) return "--";
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1000) return `${(gb / 1024).toFixed(2)} TB`;
  return `${gb.toFixed(gb >= 100 ? 0 : 1)} GB`;
}

function emptyActivitySnapshot(): ActivityDashboardSnapshot {
  const labels = ["日", "一", "二", "三", "四", "五", "六"];
  const todayIdx = new Date().getDay();
  return {
    today_date: new Date().toISOString().slice(0, 10),
    updated_at: new Date().toISOString(),
    today_total_seconds: 0,
    daily_average_seconds: 0,
    category_totals: { design_seconds: 0, media_seconds: 0, ai_seconds: 0 },
    weekly_days: labels.map((weekday_label, i) => ({
      date: "",
      weekday_label,
      design_seconds: 0,
      media_seconds: 0,
      ai_seconds: 0,
      total_seconds: 0,
      is_today: i === todayIdx,
    })),
    hourly_buckets: Array.from({ length: 24 }, (_, hour) => ({
      hour,
      design_minutes: 0,
      media_minutes: 0,
      ai_minutes: 0,
      total_minutes: 0,
    })),
    app_usages: [],
    running_apps: [],
    rest_reminder: {
      enabled: true,
      interval_minutes: 45,
      continuous_minutes: 0,
      remaining_minutes: 45,
      should_remind: false,
      last_rest_at: null,
    },
  };
}

export async function getSystemHealth(): Promise<SystemHealthSnapshot | null> {
  if (!isTauriRuntime()) return null;
  return invoke<SystemHealthSnapshot>("get_system_health");
}

export async function getDesktopShortcutStatus(): Promise<DesktopShortcutStatus> {
  if (!isTauriRuntime()) {
    return {
      supported: false,
      exists: false,
      shortcut_path: null,
      target_path: null,
      platform: "web",
      note: "桌面快捷方式仅在桌面客户端中可用",
    };
  }
  return invoke<DesktopShortcutStatus>("get_desktop_shortcut_status");
}

export async function createDesktopShortcut(): Promise<DesktopShortcutStatus> {
  if (!isTauriRuntime()) {
    throw new Error("桌面快捷方式仅在桌面客户端中可用");
  }
  return invoke<DesktopShortcutStatus>("create_desktop_shortcut");
}

export async function removeDesktopShortcut(): Promise<DesktopShortcutStatus> {
  if (!isTauriRuntime()) {
    throw new Error("桌面快捷方式仅在桌面客户端中可用");
  }
  return invoke<DesktopShortcutStatus>("remove_desktop_shortcut");
}

export async function getActivityDashboard(): Promise<ActivityDashboardSnapshot> {
  if (!isTauriRuntime()) return emptyActivitySnapshot();
  return invoke<ActivityDashboardSnapshot>("get_activity_dashboard");
}

export async function sampleCreativeActivity(
  deltaSeconds = 60,
  toolboxActive = true
): Promise<ActivityDashboardSnapshot> {
  if (!isTauriRuntime()) return emptyActivitySnapshot();
  return invoke<ActivityDashboardSnapshot>("sample_creative_activity", {
    deltaSeconds,
    toolboxActive,
  });
}

export async function recordRestBreak(): Promise<ActivityDashboardSnapshot> {
  if (!isTauriRuntime()) return emptyActivitySnapshot();
  return invoke<ActivityDashboardSnapshot>("record_rest_break");
}

export async function saveRestReminderSettings(
  enabled: boolean,
  intervalMinutes: number
): Promise<ActivityDashboardSnapshot> {
  if (!isTauriRuntime()) return emptyActivitySnapshot();
  return invoke<ActivityDashboardSnapshot>("save_rest_reminder_settings", {
    enabled,
    intervalMinutes,
  });
}
