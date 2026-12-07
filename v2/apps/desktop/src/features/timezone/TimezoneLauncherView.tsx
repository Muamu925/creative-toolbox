import {
  AlertTriangle,
  CheckCircle2,
  ChevronsUpDown,
  Clock,
  Copy,
  FolderOpen,
  Globe,
  Play,
  Plus,
  RefreshCw,
  Save,
  Search,
  ShieldAlert,
  ShieldCheck,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { SegmentedTabs } from "../../components/SegmentedTabs";
import {
  formatTimeInZone,
  searchTimezones,
  type TimezoneRegion,
} from "./catalog.ts";
import {
  buildEffectiveEnvPreview,
  createDefaultLaunchProfile,
  validateLaunchProfile,
  type AppLaunchProfile,
  type AppTargetKind,
  type DiscoveredApp,
  type LaunchPlan,
  type LaunchReceipt,
  type LinkedAccountTool,
  type LinkedToolStatus,
} from "./profiles.ts";

export interface DetectedPublicIpHint {
  ip: string;
  suggestedTimezone: string;
  countryOrCity?: string;
}

export interface TimezoneLauncherViewProps {
  platform?: string;
  profiles: AppLaunchProfile[];
  savedProfileIds?: Set<string>;
  initialSelectedId?: string;
  discoveredApps?: DiscoveredApp[];
  linkedTools?: LinkedToolStatus[];
  loadingDiscovery?: boolean;
  onChangeProfiles: (next: AppLaunchProfile[]) => void;
  onSaveProfile?: (profile: AppLaunchProfile) => Promise<void> | void;
  onDeleteProfile?: (profileId: string) => Promise<void> | void;
  onPreflightProfile?: (profile: AppLaunchProfile) => Promise<LaunchPlan | null>;
  onLaunchProfile?: (
    profile: AppLaunchProfile,
    approveHookFingerprint?: string | null
  ) => Promise<LaunchReceipt | void> | void;
  onRefreshDiscovery?: () => void;
  onBrowseApp?: (profileId: string) => void;
  onBrowseHook?: (profileId: string) => void;
  onBrowseIsolatedDir?: (profileId: string) => void;
  onDetectPublicIp?: () => Promise<DetectedPublicIpHint | null>;
}

const REGIONS: (TimezoneRegion | "全部")[] = [
  "全部",
  "美国与北美",
  "亚洲",
  "欧洲",
  "大洋洲",
  "拉丁美洲",
  "中东与非洲",
  "固定偏移",
];

const REGION_OPTIONS = REGIONS.map((r) => ({ id: r, label: r }));

const APP_KIND_OPTIONS: { value: AppTargetKind; label: string }[] = [
  { value: "macos_app", label: "macOS 应用 (.app)" },
  { value: "windows_exe", label: "Windows (.exe)" },
  { value: "windows_msix", label: "Windows MSIX" },
  { value: "cli", label: "命令行" },
];

const LINKED_TOOL_OPTIONS: { value: LinkedAccountTool; label: string }[] = [
  { value: "none", label: "无联动" },
  { value: "cc-switch", label: "CC Switch" },
  { value: "cockpit-tools", label: "Cockpit Tools" },
];

export function TimezoneLauncherView({
  platform,
  profiles,
  savedProfileIds,
  initialSelectedId,
  discoveredApps = [],
  linkedTools = [],
  loadingDiscovery = false,
  onChangeProfiles,
  onSaveProfile,
  onDeleteProfile,
  onPreflightProfile,
  onLaunchProfile,
  onRefreshDiscovery,
  onBrowseApp,
  onBrowseHook,
  onBrowseIsolatedDir,
  onDetectPublicIp,
}: TimezoneLauncherViewProps) {
  const isWindows = platform === "windows";
  const [selectedId, setSelectedId] = useState<string>(
    initialSelectedId || profiles[0]?.id || ""
  );
  const [tzQuery, setTzQuery] = useState("");
  const [tzRegion, setTzRegion] = useState<TimezoneRegion | "全部">("全部");
  const [now, setNow] = useState(() => new Date());
  const [ipHint, setIpHint] = useState<DetectedPublicIpHint | null>(null);
  const [probingIp, setProbingIp] = useState(false);

  const [saving, setSaving] = useState(false);
  const [preflighting, setPreflighting] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [plan, setPlan] = useState<LaunchPlan | null>(null);
  const [approvedFingerprint, setApprovedFingerprint] = useState<string | null>(null);
  const [receipt, setReceipt] = useState<LaunchReceipt | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [newEnvKey, setNewEnvKey] = useState("");
  const [newEnvVal, setNewEnvVal] = useState("");

  useEffect(() => {
    if (initialSelectedId && profiles.some((p) => p.id === initialSelectedId)) {
      setSelectedId(initialSelectedId);
    }
  }, [initialSelectedId, profiles]);

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  const current =
    profiles.find((p) => p.id === selectedId) ?? profiles[0] ?? null;

  useEffect(() => {
    setPlan(null);
    setApprovedFingerprint(null);
    setReceipt(null);
    setActionError(null);
  }, [current?.id]);

  const filteredZones = useMemo(
    () => searchTimezones(tzQuery, tzRegion),
    [tzQuery, tzRegion]
  );

  const localZoneId = useMemo(
    () => Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC",
    []
  );

  const localClock = useMemo(
    () => formatTimeInZone(now, localZoneId),
    [now, localZoneId]
  );

  const targetClock = useMemo(
    () => (current ? formatTimeInZone(now, current.timezone) : null),
    [now, current]
  );

  const validation = useMemo(
    () => (current ? validateLaunchProfile(current) : null),
    [current]
  );

  const envPreview = useMemo(
    () => (current ? buildEffectiveEnvPreview(current) : {}),
    [current]
  );

  const selectedLinkedStatus = useMemo(
    () => linkedTools.find((t) => t.tool === current?.linkedTool) ?? null,
    [linkedTools, current?.linkedTool]
  );

  const updateCurrent = (patch: Partial<AppLaunchProfile>) => {
    if (!current) return;
    setPlan(null);
    setApprovedFingerprint(null);
    setActionError(null);
    onChangeProfiles(
      profiles.map((p) => (p.id === current.id ? { ...p, ...patch } : p))
    );
  };

  const handleAddProfile = () => {
    const id = `profile-${Date.now()}`;
    const created = createDefaultLaunchProfile(id);
    onChangeProfiles([...profiles, created]);
    setSelectedId(id);
  };

  const handleDuplicate = () => {
    if (!current) return;
    const id = `profile-${Date.now()}`;
    const copy: AppLaunchProfile = {
      ...current,
      id,
      name: `${current.name}（副本）`,
      args: [...(current.args ?? [])],
      hookArgs: [...(current.hookArgs ?? [])],
      extraEnv: { ...current.extraEnv },
    };
    onChangeProfiles([...profiles, copy]);
    setSelectedId(id);
  };

  const handleDelete = async (id: string) => {
    setActionError(null);
    if (onDeleteProfile && savedProfileIds?.has(id)) {
      await onDeleteProfile(id);
    } else {
      const next = profiles.filter((p) => p.id !== id);
      onChangeProfiles(next);
    }
    if (selectedId === id) {
      const remaining = profiles.filter((p) => p.id !== id);
      setSelectedId(remaining[0]?.id ?? "");
    }
  };

  const handleSave = async () => {
    if (!current || !onSaveProfile) return;
    setSaving(true);
    setActionError(null);
    try {
      await onSaveProfile(current);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handlePreflight = async (): Promise<LaunchPlan | null> => {
    if (!current || !onPreflightProfile) return null;
    setPreflighting(true);
    setActionError(null);
    try {
      const nextPlan = await onPreflightProfile(current);
      setPlan(nextPlan);
      setApprovedFingerprint(null);
      return nextPlan;
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
      return null;
    } finally {
      setPreflighting(false);
    }
  };

  const handleLaunch = async () => {
    if (!current || !onLaunchProfile) return;
    setLaunching(true);
    setActionError(null);
    setReceipt(null);
    try {
      let currentPlan = plan;
      if (!currentPlan && onPreflightProfile) {
        currentPlan = await onPreflightProfile(current);
        setPlan(currentPlan);
      }

      const hookCheck = currentPlan?.hook_check;
      if (
        hookCheck &&
        hookCheck.requires_approval &&
        approvedFingerprint !== hookCheck.fingerprint
      ) {
        setActionError("请先在预检结果中核对 Hook SHA-256 指纹并确认授权。");
        return;
      }

      const result = await onLaunchProfile(current, approvedFingerprint);
      if (result) {
        setReceipt(result);
        setApprovedFingerprint(null);
        if (onPreflightProfile) {
          const refreshedPlan = await onPreflightProfile(current);
          setPlan(refreshedPlan);
        }
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setActionError(msg);
      if (onPreflightProfile) {
        try {
          const refreshed = await onPreflightProfile(current);
          setPlan(refreshed);
        } catch {
          // 保留原错误信息
        }
      }
    } finally {
      setLaunching(false);
    }
  };

  const handleProbeIp = async () => {
    if (!onDetectPublicIp) return;
    setProbingIp(true);
    setActionError(null);
    try {
      const hint = await onDetectPublicIp();
      setIpHint(hint);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : "出口 IP 检测失败");
    } finally {
      setProbingIp(false);
    }
  };

  const handlePickDiscoveredApp = (path: string) => {
    const app = discoveredApps.find((a) => a.path === path);
    if (!app || !current) return;
    const isDefaultName =
      current.name === "新建应用启动档案" || current.appPath.trim() === "";
    updateCurrent({
      appPath: app.path,
      appKind: app.app_kind,
      name: isDefaultName ? `${app.name} · ${current.timezone}` : current.name,
    });
  };

  const handleAddEnvRow = () => {
    if (!current) return;
    const k = newEnvKey.trim().toUpperCase();
    if (!k) return;
    updateCurrent({
      extraEnv: {
        ...current.extraEnv,
        [k]: newEnvVal,
      },
    });
    setNewEnvKey("");
    setNewEnvVal("");
  };

  const handleRemoveEnvRow = (key: string) => {
    if (!current) return;
    const copy = { ...current.extraEnv };
    delete copy[key];
    updateCurrent({ extraEnv: copy });
  };

  const hookNeedsConfirm = Boolean(
    plan?.hook_check?.requires_approval &&
      approvedFingerprint !== plan?.hook_check?.fingerprint
  );

  return (
    <div className="space-y-5">
      {/* Compact Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-1.5">
          {profiles.map((p) => {
            const active = current?.id === p.id;
            const saved = savedProfileIds ? savedProfileIds.has(p.id) : true;
            return (
              <button
                key={p.id}
                type="button"
                onClick={() => setSelectedId(p.id)}
                className={`apple-btn h-[30px] px-3 text-[12px] ${
                  active ? "apple-btn-primary" : "apple-btn-secondary"
                }`}
              >
                <span className="max-w-[140px] truncate">{p.name}</span>
                {!saved && (
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      active ? "bg-white/80" : "bg-[var(--apple-orange)]"
                    }`}
                  />
                )}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          {onRefreshDiscovery && (
            <button
              type="button"
              disabled={loadingDiscovery}
              onClick={onRefreshDiscovery}
              className="apple-btn apple-btn-secondary h-[30px] px-3 text-[12px]"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${loadingDiscovery ? "animate-spin" : ""}`}
                strokeWidth={1.8}
              />
              <span>刷新应用</span>
            </button>
          )}
          <button
            type="button"
            onClick={handleAddProfile}
            className="apple-btn apple-btn-primary h-[30px] px-3.5 text-[12px]"
          >
            <Plus className="h-3.5 w-3.5" strokeWidth={2} />
            <span>新建配置</span>
          </button>
        </div>
      </div>

      {!current ? (
        <div className="apple-group">
          <div className="apple-row justify-center py-12 text-[13px] text-[var(--ink-muted)]">
            暂无启动配置
          </div>
        </div>
      ) : (
        <div className="space-y-5">
          {/* Dual Clock Hero Strip */}
          {targetClock && (
            <div className="apple-group-padded p-4">
              <div className="flex flex-wrap items-center justify-between gap-4">
                <div className="flex flex-wrap items-center gap-6">
                  <div>
                    <p className="text-[11px] text-[var(--ink-muted)]">
                      本机 · {localClock.offsetLabel}
                    </p>
                    <p className="tabular-nums mt-0.5 font-mono text-[22px] font-semibold tracking-tight text-[var(--ink-primary)]">
                      {localClock.displayTime}
                    </p>
                  </div>

                  <span className="h-8 w-[0.5px] bg-[var(--divider)]" />

                  <div>
                    <p className="flex items-center gap-1.5 text-[11px] text-[var(--apple-blue-ink)]">
                      <Clock className="h-3 w-3" strokeWidth={2} />
                      <span>
                        {current.timezone} · {targetClock.offsetLabel}（
                        {targetClock.diffFromLocalHours >= 0 ? "+" : ""}
                        {targetClock.diffFromLocalHours}h）
                      </span>
                    </p>
                    <p className="tabular-nums mt-0.5 font-mono text-[22px] font-semibold tracking-tight text-[var(--ink-primary)]">
                      {targetClock.displayTime}
                    </p>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  {onDetectPublicIp && (
                    <button
                      type="button"
                      disabled={probingIp}
                      onClick={handleProbeIp}
                      className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
                    >
                      <Globe className="h-3.5 w-3.5" strokeWidth={1.8} />
                      <span>{probingIp ? "检测中…" : "出口 IP"}</span>
                    </button>
                  )}
                  {onPreflightProfile && (
                    <button
                      type="button"
                      disabled={preflighting || !validation?.valid}
                      onClick={() => void handlePreflight()}
                      className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
                    >
                      <ShieldCheck className="h-3.5 w-3.5" strokeWidth={1.8} />
                      <span>{preflighting ? "预检中…" : "预检"}</span>
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={
                      launching ||
                      !validation?.valid ||
                      !onLaunchProfile ||
                      hookNeedsConfirm
                    }
                    onClick={() => void handleLaunch()}
                    className="apple-btn apple-btn-primary h-8 px-4 text-[12.5px]"
                  >
                    <Play className="h-3 w-3 fill-current" />
                    <span>{launching ? "启动中…" : "启动"}</span>
                  </button>
                </div>
              </div>

              {ipHint && (
                <div className="mt-3 flex items-center justify-between border-t border-[var(--divider)] pt-2.5 text-[12px]">
                  <span className="font-mono text-[var(--ink-secondary)]">
                    出口 {ipHint.ip} → {ipHint.suggestedTimezone}
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      updateCurrent({ timezone: ipHint.suggestedTimezone })
                    }
                    className="font-medium text-[var(--apple-blue-ink)] hover:underline"
                  >
                    套用
                  </button>
                </div>
              )}
            </div>
          )}

          {actionError && (
            <div className="flex items-start gap-2 rounded-[12px] border border-[var(--apple-red-border)] bg-[var(--apple-red-soft)] px-4 py-2.5 text-[12px] text-[var(--apple-red)]">
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" strokeWidth={1.8} />
              <span>{actionError}</span>
            </div>
          )}

          {validation &&
            (validation.errors.length > 0 || validation.warnings.length > 0) && (
              <div className="space-y-1.5">
                {validation.errors.map((err) => (
                  <div
                    key={err}
                    className="flex items-center gap-2 rounded-[12px] border border-[var(--apple-red-border)] bg-[var(--apple-red-soft)] px-4 py-2 text-[12px] text-[var(--apple-red)]"
                  >
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0" strokeWidth={1.8} />
                    <span>{err}</span>
                  </div>
                ))}
                {validation.warnings.map((warn) => (
                  <div
                    key={warn}
                    className="rounded-[12px] border border-[var(--apple-orange-border)] bg-[var(--apple-orange-soft)] px-4 py-2 text-[12px] text-[var(--apple-orange)]"
                  >
                    {warn}
                  </div>
                ))}
              </div>
            )}

          {/* Profile Settings Apple Group */}
          <section className="space-y-2">
            <div className="flex items-center justify-between px-2">
              <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                启动配置
              </h2>
              <div className="flex items-center gap-1.5">
                {onSaveProfile && (
                  <button
                    type="button"
                    disabled={saving || !validation?.valid}
                    onClick={() => void handleSave()}
                    className="apple-btn apple-btn-secondary h-6 px-2.5 text-[11.5px]"
                  >
                    <Save className="h-3 w-3" strokeWidth={1.8} />
                    <span>{saving ? "保存中…" : "保存"}</span>
                  </button>
                )}
                <button
                  type="button"
                  title="复制配置"
                  onClick={handleDuplicate}
                  className="apple-btn apple-btn-ghost h-6 w-6 p-0"
                >
                  <Copy className="h-3 w-3" strokeWidth={1.8} />
                </button>
                <button
                  type="button"
                  title="删除配置"
                  onClick={() => void handleDelete(current.id)}
                  className="apple-btn apple-btn-ghost h-6 w-6 p-0 text-[var(--apple-red)] hover:bg-[var(--apple-red-soft)] hover:text-[var(--apple-red)]"
                >
                  <Trash2 className="h-3 w-3" strokeWidth={1.8} />
                </button>
              </div>
            </div>

            <div className="apple-group">
              <div className="apple-row">
                <label className="text-[13px] text-[var(--ink-primary)]">名称</label>
                <input
                  type="text"
                  aria-label="配置名称"
                  value={current.name}
                  onChange={(e) => updateCurrent({ name: e.target.value })}
                  className="apple-input h-8 w-[260px] px-2.5 text-[13px]"
                />
              </div>

              {discoveredApps.length > 0 && (
                <div className="apple-row">
                  <span className="text-[13px] text-[var(--ink-primary)]">
                    已安装应用
                  </span>
                  <div className="apple-inline-select-wrap">
                    <select
                      aria-label="选择已安装应用"
                      value=""
                      onChange={(e) => handlePickDiscoveredApp(e.target.value)}
                      className="apple-inline-select"
                    >
                      <option value="">选择以填充（{discoveredApps.length}）</option>
                      {discoveredApps.map((app) => (
                        <option key={app.path} value={app.path}>
                          {app.name}
                        </option>
                      ))}
                    </select>
                    <ChevronsUpDown
                      className="pointer-events-none absolute right-1.5 h-3.5 w-3.5 text-[var(--ink-muted)]"
                      strokeWidth={2}
                    />
                  </div>
                </div>
              )}

              <div className="apple-row">
                <label className="shrink-0 text-[13px] text-[var(--ink-primary)]">
                  应用路径
                </label>
                <div className="flex min-w-0 flex-1 max-w-[440px] items-center gap-2">
                  <input
                    type="text"
                    value={current.appPath}
                    placeholder={
                      isWindows
                        ? "C:\\Users\\You\\AppData\\Local\\Programs\\App.exe"
                        : "/Applications/Codex.app"
                    }
                    onChange={(e) => updateCurrent({ appPath: e.target.value })}
                    className="apple-input h-8 min-w-0 flex-1 px-2.5 font-mono text-[12px]"
                  />
                  {onBrowseApp && (
                    <button
                      type="button"
                      onClick={() => onBrowseApp(current.id)}
                      className="apple-btn apple-btn-secondary h-8 shrink-0 px-2.5 text-[12px]"
                    >
                      <FolderOpen className="h-3.5 w-3.5" strokeWidth={1.8} />
                    </button>
                  )}
                </div>
              </div>

              <div className="apple-row">
                <span className="text-[13px] text-[var(--ink-primary)]">目标类型</span>
                <div className="apple-inline-select-wrap">
                  <select
                    value={current.appKind}
                    onChange={(e) =>
                      updateCurrent({ appKind: e.target.value as AppTargetKind })
                    }
                    className="apple-inline-select"
                  >
                    {APP_KIND_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                  <ChevronsUpDown
                    className="pointer-events-none absolute right-1.5 h-3.5 w-3.5 text-[var(--ink-muted)]"
                    strokeWidth={2}
                  />
                </div>
              </div>

              <div className="apple-row">
                <label className="text-[13px] text-[var(--ink-primary)]">代理地址</label>
                <input
                  type="text"
                  value={current.proxyUrl ?? ""}
                  placeholder="http://127.0.0.1:7890"
                  onChange={(e) => updateCurrent({ proxyUrl: e.target.value })}
                  className="apple-input h-8 w-[260px] px-2.5 font-mono text-[12px]"
                />
              </div>

              <div className="apple-row">
                <label className="shrink-0 text-[13px] text-[var(--ink-primary)]">
                  独立数据目录
                </label>
                <div className="flex min-w-0 flex-1 max-w-[440px] items-center gap-2">
                  <input
                    type="text"
                    value={current.isolatedDataDir ?? ""}
                    placeholder="可选"
                    onChange={(e) =>
                      updateCurrent({ isolatedDataDir: e.target.value })
                    }
                    className="apple-input h-8 min-w-0 flex-1 px-2.5 font-mono text-[12px]"
                  />
                  {onBrowseIsolatedDir && (
                    <button
                      type="button"
                      onClick={() => onBrowseIsolatedDir(current.id)}
                      className="apple-btn apple-btn-secondary h-8 shrink-0 px-2.5 text-[12px]"
                    >
                      <FolderOpen className="h-3.5 w-3.5" strokeWidth={1.8} />
                    </button>
                  )}
                </div>
              </div>

              {!isWindows && (
                <div className="apple-row">
                  <span className="text-[13px] text-[var(--ink-primary)]">工具联动</span>
                  <div className="apple-inline-select-wrap">
                    <select
                      value={current.linkedTool}
                      onChange={(e) =>
                        updateCurrent({
                          linkedTool: e.target.value as LinkedAccountTool,
                        })
                      }
                      className="apple-inline-select"
                    >
                      {LINKED_TOOL_OPTIONS.map((opt) => (
                        <option key={opt.value} value={opt.value}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                    <ChevronsUpDown
                      className="pointer-events-none absolute right-1.5 h-3.5 w-3.5 text-[var(--ink-muted)]"
                      strokeWidth={2}
                    />
                  </div>
                </div>
              )}

              {!isWindows &&
                (current.linkedTool !== "none" ||
                  Boolean(current.preLaunchHook?.trim())) && (
                <>
                  <div className="apple-row">
                    <label className="text-[13px] text-[var(--ink-primary)]">
                      关联配置标识
                    </label>
                    <input
                      type="text"
                      value={current.linkedProfileRef ?? ""}
                      placeholder="例如 work-us"
                      onChange={(e) =>
                        updateCurrent({ linkedProfileRef: e.target.value })
                      }
                      className="apple-input h-8 w-[260px] px-2.5 font-mono text-[12px]"
                    />
                  </div>
                  <div className="apple-row">
                    <label className="shrink-0 text-[13px] text-[var(--ink-primary)]">
                      启动前 Hook
                    </label>
                    <div className="flex min-w-0 flex-1 max-w-[440px] items-center gap-2">
                      <input
                        type="text"
                        value={current.preLaunchHook ?? ""}
                        placeholder="可执行文件绝对路径"
                        onChange={(e) =>
                          updateCurrent({ preLaunchHook: e.target.value })
                        }
                        className="apple-input h-8 min-w-0 flex-1 px-2.5 font-mono text-[12px]"
                      />
                      {onBrowseHook && (
                        <button
                          type="button"
                          onClick={() => onBrowseHook(current.id)}
                          className="apple-btn apple-btn-secondary h-8 shrink-0 px-2.5 text-[12px]"
                        >
                          选择
                        </button>
                      )}
                    </div>
                  </div>
                </>
              )}

              <div className="apple-row">
                <label className="text-[13px] text-[var(--ink-primary)]">启动参数</label>
                <input
                  type="text"
                  value={(current.args ?? []).join(" ")}
                  placeholder="空格分隔"
                  onChange={(e) =>
                    updateCurrent({
                      args: e.target.value
                        .split(/\s+/)
                        .map((s) => s.trim())
                        .filter(Boolean),
                    })
                  }
                  className="apple-input h-8 w-[260px] px-2.5 font-mono text-[12px]"
                />
              </div>
            </div>

            {selectedLinkedStatus && selectedLinkedStatus.profile_hints.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5 px-2 text-[11.5px] text-[var(--ink-muted)]">
                <span>检测到：</span>
                {selectedLinkedStatus.profile_hints.map((hint) => (
                  <button
                    key={hint}
                    type="button"
                    onClick={() => updateCurrent({ linkedProfileRef: hint })}
                    className="rounded-full bg-[var(--bg-group)] px-2.5 py-0.5 font-mono text-[11px] text-[var(--ink-primary)] hover:bg-[var(--bg-row-hover)]"
                  >
                    {hint}
                  </button>
                ))}
              </div>
            )}
          </section>

          {/* Timezone Selection Group */}
          <section className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2 px-2">
              <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                目标时区
              </h2>
              <div className="apple-search-pill flex h-[26px] w-[190px] items-center px-2.5">
                <Search
                  className="mr-1.5 h-3 w-3 shrink-0 text-[var(--ink-muted)]"
                  strokeWidth={2}
                />
                <input
                  type="search"
                  value={tzQuery}
                  onChange={(e) => setTzQuery(e.target.value)}
                  placeholder="城市或 IANA"
                  className="w-full bg-transparent text-[12px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none"
                />
              </div>
            </div>

            <div className="apple-group-padded space-y-3 p-4">
              <SegmentedTabs
                id="apple-tz-regions"
                options={REGION_OPTIONS}
                value={tzRegion}
                onChange={(v) => setTzRegion(v as TimezoneRegion | "全部")}
                size="sm"
              />

              <div className="grid max-h-[190px] grid-cols-1 gap-1.5 overflow-y-auto pr-1 sm:grid-cols-2">
                {filteredZones.slice(0, 60).map((tz) => {
                  const selected = current.timezone === tz.id;
                  return (
                    <button
                      key={tz.id}
                      type="button"
                      onClick={() => updateCurrent({ timezone: tz.id })}
                      className={`flex items-center justify-between rounded-[10px] px-3 py-2 text-left text-[12px] transition-colors ${
                        selected
                          ? "bg-[var(--apple-blue)] text-white"
                          : "bg-[var(--bg-group-elevated)] text-[var(--ink-primary)] hover:bg-[var(--bg-row-hover)]"
                      }`}
                    >
                      <div className="min-w-0">
                        <p className="truncate font-medium">{tz.labelZh}</p>
                        <p
                          className={`truncate font-mono text-[10px] ${
                            selected ? "text-white/80" : "text-[var(--ink-muted)]"
                          }`}
                        >
                          {tz.id}
                        </p>
                      </div>
                      <span
                        className={`ml-2 shrink-0 text-[10.5px] ${
                          selected ? "text-white/80" : "text-[var(--ink-muted)]"
                        }`}
                      >
                        {tz.country}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          </section>

          {/* Extra Env & Preview */}
          <section className="space-y-2">
            <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
              环境变量
            </h2>
            <div className="apple-group-padded space-y-3 p-4">
              {Object.entries(current.extraEnv).length > 0 && (
                <div className="flex flex-wrap gap-1.5">
                  {Object.entries(current.extraEnv).map(([k, v]) => (
                    <span
                      key={k}
                      className="inline-flex items-center gap-1.5 rounded-full bg-[var(--bg-group-elevated)] px-2.5 py-0.5 font-mono text-[11px] text-[var(--ink-primary)] ring-1 ring-[var(--border-group)]"
                    >
                      <span>
                        {k}={v}
                      </span>
                      <button
                        type="button"
                        onClick={() => handleRemoveEnvRow(k)}
                        className="text-[var(--ink-muted)] hover:text-[var(--apple-red)]"
                      >
                        <X className="h-3 w-3" strokeWidth={2} />
                      </button>
                    </span>
                  ))}
                </div>
              )}

              <div className="flex flex-wrap gap-2">
                <input
                  type="text"
                  value={newEnvKey}
                  onChange={(e) => setNewEnvKey(e.target.value)}
                  placeholder="KEY"
                  className="apple-input h-8 w-[140px] px-2.5 font-mono text-[12px]"
                />
                <input
                  type="text"
                  value={newEnvVal}
                  onChange={(e) => setNewEnvVal(e.target.value)}
                  placeholder="VALUE"
                  className="apple-input h-8 min-w-[120px] flex-1 px-2.5 font-mono text-[12px]"
                />
                <button
                  type="button"
                  onClick={handleAddEnvRow}
                  className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
                >
                  添加
                </button>
              </div>

              <div className="rounded-[10px] bg-[var(--bg-code)] p-3 text-[11px] text-[var(--ink-code)]">
                <p className="mb-1 flex items-center gap-1.5 font-medium text-[var(--ink-code-muted)]">
                  <Terminal className="h-3 w-3" strokeWidth={1.8} />
                  <span>生效预览</span>
                </p>
                <pre className="overflow-x-auto font-mono leading-relaxed">
                  {Object.entries(envPreview)
                    .map(([k, v]) => `${k}=${v}`)
                    .join("\n") || "（无）"}
                </pre>
              </div>
            </div>
          </section>

          {/* Preflight Plan & Hook SHA-256 Verification */}
          {plan && (
            <div className="apple-group-padded space-y-3 p-4">
              <div className="flex items-center justify-between gap-2">
                <h4 className="flex items-center gap-1.5 text-[13px] font-medium text-[var(--ink-primary)]">
                  <ShieldCheck
                    className="h-4 w-4 text-[var(--apple-blue)]"
                    strokeWidth={1.9}
                  />
                  <span>预检计划</span>
                </h4>
                <span className="font-mono text-[10.5px] text-[var(--ink-muted)]">
                  {plan.plan_digest.slice(0, 16)}
                </span>
              </div>

              <p className="break-all font-mono text-[11px] text-[var(--ink-secondary)]">
                {plan.resolved_target}
              </p>

              {plan.hook_check && (
                <div
                  className={`space-y-2 rounded-[10px] border p-3.5 ${
                    plan.hook_check.requires_approval
                      ? "border-[var(--apple-orange-border)] bg-[var(--apple-orange-soft)]"
                      : "border-[var(--apple-green-border)] bg-[var(--apple-green-soft)]"
                  }`}
                >
                  <div className="flex items-center gap-1.5 text-[12px] font-medium text-[var(--ink-primary)]">
                    <ShieldAlert
                      className={`h-4 w-4 ${
                        plan.hook_check.requires_approval
                          ? "text-[var(--apple-orange)]"
                          : "text-[var(--apple-green)]"
                      }`}
                      strokeWidth={1.8}
                    />
                    <span>
                      {plan.hook_check.already_approved
                        ? "Hook 指纹已校验"
                        : plan.hook_check.changed_since_last_approval
                        ? "Hook 指纹已变更，请重新授权"
                        : "请核对 Hook SHA-256 指纹"}
                    </span>
                  </div>
                  <div className="space-y-0.5 font-mono text-[11px] text-[var(--ink-secondary)]">
                    <p className="break-all">{plan.hook_check.executable_path}</p>
                    <p className="break-all">
                      SHA-256: {plan.hook_check.executable_sha256}
                    </p>
                  </div>
                  {plan.hook_check.requires_approval && (
                    <label className="flex cursor-pointer items-center gap-2 pt-1 text-[12px] font-medium text-[var(--ink-primary)]">
                      <input
                        type="checkbox"
                        checked={
                          approvedFingerprint === plan.hook_check.fingerprint
                        }
                        onChange={(e) =>
                          setApprovedFingerprint(
                            e.target.checked ? plan.hook_check!.fingerprint : null
                          )
                        }
                        className="h-4 w-4 accent-[var(--apple-blue)]"
                      />
                      <span>授权执行该 Hook</span>
                    </label>
                  )}
                </div>
              )}
            </div>
          )}

          {receipt && (
            <div className="space-y-1.5 rounded-[12px] border border-[var(--apple-green-border)] bg-[var(--apple-green-soft)] p-3.5 text-[12px] text-[var(--apple-green)]">
              <div className="flex items-center gap-1.5 font-medium">
                <CheckCircle2 className="h-4 w-4" strokeWidth={2} />
                <span>
                  已启动目标进程{receipt.pid ? ` · PID ${receipt.pid}` : ""}
                </span>
              </div>
              <p className="font-mono text-[11px]">
                {receipt.injected_env_keys.join(", ")}
              </p>
              {receipt.hook_stdout && (
                <pre className="rounded-[8px] bg-[var(--bg-group-elevated)] p-2 font-mono text-[11px] text-[var(--ink-primary)]">
                  {receipt.hook_stdout}
                </pre>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
