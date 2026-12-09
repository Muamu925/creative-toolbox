import { getCurrentWebview } from "@tauri-apps/api/webview";
import { AlertTriangle, CheckCircle2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { CommandPalette } from "./components/CommandPalette";
import { DropOverlay } from "./components/DropOverlay";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import type { AssistantSurfaceMode } from "./features/assistant/AssistantDrawer";
import type { FontAsset, FontLicenseTag } from "./features/fonts/model";
import {
  fromBackendProfile,
  toBackendProfile,
  type AppLaunchProfile,
  type DiscoveredApp,
  type LinkedToolStatus,
} from "./features/timezone/profiles";
import {
  getAssistantConfig,
  saveAssistantConfig,
  toggleAssistantFloatingWindow,
  toggleTelemetryHudWindow,
  type AssistantConfigUpdate,
  type AssistantConfigView,
} from "./lib/assistant";
import {
  getAutosaveStatus,
  markAutosaveReopenVerified,
  saveAutosaveGuardConfig,
  type AutosaveDocumentView,
  type AutosaveSnapshot,
} from "./lib/autosave";
import {
  addFontFolder,
  createFontGroup,
  exportFontGlyphIndex,
  getAipBridgeStatus,
  getFontShelf,
  removeFontFolder,
  toggleFontTempActivation,
  updateFontMetadata,
  type AipBridgeStatus,
  type FontShelfSnapshot,
} from "./lib/fonts";
import {
  deleteLaunchProfile,
  detectLinkedAccountTools,
  discoverLocalApps,
  executeLaunchProfile,
  listLaunchProfiles,
  preflightLaunchProfile,
  probePublicIpTimezone,
  saveLaunchProfile,
} from "./lib/launcher";
import {
  createDesktopShortcut,
  getActivityDashboard,
  getSystemHealth,
  recordRestBreak,
  sampleCreativeActivity,
  saveRestReminderSettings,
  type ActivityDashboardSnapshot,
  type SystemHealthSnapshot,
} from "./lib/system";
import {
  captureScreenOcr,
  copyClipboardText,
  pickScreenColor,
  toggleKeepAwake,
} from "./lib/toolkit";
import {
  getAppPaths,
  getMarketplaceIndex,
  isTauriRuntime,
  launchExternalTool,
  listExternalTools,
  listPlugins,
  listRuntimes,
  openPathInOs,
  pickSinglePathDialog,
  rescanPlugins,
} from "./lib/tauri";
import { useThemeMode } from "./lib/theme";
import {
  checkAppUpdate,
  getUpdaterState,
  type UpdateCheckReport,
  type UpdaterStateView,
} from "./lib/updater";
import { WorkbenchPage } from "./pages/WorkbenchPage";
import type {
  AiSubTab,
  AppPathsInfo,
  DesignSubTab,
  ExtensionsSubTab,
  ExternalToolView,
  MarketplaceIndex,
  NavLocation,
  NavTab,
  PluginRegistry,
  RuntimeView,
} from "./types/plugin";

const AssistantDrawer = lazy(() =>
  import("./features/assistant/AssistantDrawer").then((m) => ({
    default: m.AssistantDrawer,
  }))
);
const AiHubPage = lazy(() =>
  import("./pages/AiHubPage").then((m) => ({ default: m.AiHubPage }))
);
const DesignHubPage = lazy(() =>
  import("./pages/DesignHubPage").then((m) => ({ default: m.DesignHubPage }))
);
const ExtensionsHubPage = lazy(() =>
  import("./pages/ExtensionsHubPage").then((m) => ({
    default: m.ExtensionsHubPage,
  }))
);
const ExternalHubPage = lazy(() =>
  import("./pages/ExternalHubPage").then((m) => ({
    default: m.ExternalHubPage,
  }))
);
const PluginRunnerPage = lazy(() =>
  import("./pages/PluginRunnerPage").then((m) => ({
    default: m.PluginRunnerPage,
  }))
);

const TAB_SHORTCUTS: NavTab[] = [
  "workbench",
  "design",
  "ai",
  "runner",
  "external",
  "extensions",
];

function sameLocation(a: NavLocation, b: NavLocation): boolean {
  return (
    a.tab === b.tab &&
    a.designSub === b.designSub &&
    a.aiSub === b.aiSub &&
    a.extensionsSub === b.extensionsSub
  );
}

const INITIAL_ACTIVITY: ActivityDashboardSnapshot = {
  today_date: "",
  updated_at: "",
  today_total_seconds: 0,
  daily_average_seconds: 0,
  category_totals: { design_seconds: 0, media_seconds: 0, ai_seconds: 0 },
  weekly_days: ["日", "一", "二", "三", "四", "五", "六"].map(
    (weekday_label, i) => ({
      date: "",
      weekday_label,
      design_seconds: 0,
      media_seconds: 0,
      ai_seconds: 0,
      total_seconds: 0,
      is_today: i === new Date().getDay(),
    })
  ),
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

export default function App() {
  const {
    mode: themeMode,
    resolved: resolvedTheme,
    setMode: setThemeMode,
  } = useThemeMode();

  const [lastDesignSub, setLastDesignSub] = useState<DesignSubTab>("autosave");
  const [lastAiSub, setLastAiSub] = useState<AiSubTab>("launcher");
  const [lastExtensionsSub, setLastExtensionsSub] =
    useState<ExtensionsSubTab>("plugins");

  const [history, setHistory] = useState<NavLocation[]>([
    { tab: "workbench" },
  ]);
  const [historyIndex, setHistoryIndex] = useState(0);
  const activeLoc = history[historyIndex] ?? { tab: "workbench" };
  const activeTab = activeLoc.tab;

  const navigate = useCallback(
    (raw: NavLocation) => {
      const normalized: NavLocation = {
        tab: raw.tab,
        designSub:
          raw.tab === "design" ? raw.designSub ?? lastDesignSub : undefined,
        aiSub: raw.tab === "ai" ? raw.aiSub ?? lastAiSub : undefined,
        extensionsSub:
          raw.tab === "extensions"
            ? raw.extensionsSub ?? lastExtensionsSub
            : undefined,
      };
      if (normalized.designSub) setLastDesignSub(normalized.designSub);
      if (normalized.aiSub) setLastAiSub(normalized.aiSub);
      if (normalized.extensionsSub)
        setLastExtensionsSub(normalized.extensionsSub);

      if (sameLocation(normalized, activeLoc)) return;
      setHistory((prev) => [...prev.slice(0, historyIndex + 1), normalized]);
      setHistoryIndex((idx) => idx + 1);
    },
    [activeLoc, historyIndex, lastDesignSub, lastAiSub, lastExtensionsSub]
  );

  const navigateTab = useCallback(
    (tab: NavTab) => navigate({ tab }),
    [navigate]
  );

  const canGoBack = historyIndex > 0;
  const canGoForward = historyIndex < history.length - 1;
  const handleGoBack = useCallback(() => {
    setHistoryIndex((idx) => Math.max(0, idx - 1));
  }, []);
  const handleGoForward = useCallback(() => {
    setHistoryIndex((idx) => Math.min(history.length - 1, idx + 1));
  }, [history.length]);

  const [paletteOpen, setPaletteOpen] = useState(false);

  const [registry, setRegistry] = useState<PluginRegistry>({
    plugins: [],
    load_errors: [],
  });
  const [externalTools, setExternalTools] = useState<ExternalToolView[]>([]);
  const [runtimes, setRuntimes] = useState<RuntimeView[]>([]);
  const [marketplace, setMarketplace] = useState<MarketplaceIndex>({
    schema_version: 1,
    updated_at: "",
    plugins: [],
  });
  const [appPaths, setAppPaths] = useState<AppPathsInfo | null>(null);

  // Workbench Dashboard state (System Telemetry + Creative Activity)
  const [systemHealth, setSystemHealth] =
    useState<SystemHealthSnapshot | null>(null);
  const [systemLoading, setSystemLoading] = useState(false);
  const [activity, setActivity] =
    useState<ActivityDashboardSnapshot>(INITIAL_ACTIVITY);

  // Design Hub state (Autosave + Font Shelf + Illustrator .aip Bridge)
  const [autosaveSnapshot, setAutosaveSnapshot] =
    useState<AutosaveSnapshot | null>(null);
  const [autosaveLoading, setAutosaveLoading] = useState(false);
  const autosaveInFlight = useRef(false);
  const [fontShelf, setFontShelf] = useState<FontShelfSnapshot | null>(null);
  const [aipBridgeStatus, setAipBridgeStatus] =
    useState<AipBridgeStatus | null>(null);
  const [syncingGlyphIndex, setSyncingGlyphIndex] = useState(false);

  // AI Hub state (Environment Launcher + BYOK Assistant)
  const [launchProfiles, setLaunchProfiles] = useState<AppLaunchProfile[]>([]);
  const [savedProfileIds, setSavedProfileIds] = useState<Set<string>>(
    new Set()
  );
  const [focusedProfileId, setFocusedProfileId] = useState<string | null>(null);
  const [discoveredApps, setDiscoveredApps] = useState<DiscoveredApp[]>([]);
  const [linkedTools, setLinkedTools] = useState<LinkedToolStatus[]>([]);
  const [loadingDiscovery, setLoadingDiscovery] = useState(false);
  const [assistantConfig, setAssistantConfig] =
    useState<AssistantConfigView | null>(null);
  const [assistantOpen, setAssistantOpen] = useState(false);
  const [assistantSurfaceMode, setAssistantSurfaceMode] =
    useState<AssistantSurfaceMode>("docked");

  // Online Self-Updater state
  const [updaterState, setUpdaterState] = useState<UpdaterStateView | null>(null);
  const [updateReport, setUpdateReport] = useState<UpdateCheckReport | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  const [selectedPluginId, setSelectedPluginId] = useState<string | null>(null);
  const [droppedFiles, setDroppedFiles] = useState<string[]>([]);
  const [runnerFiles, setRunnerFiles] = useState<string[]>([]);
  const [dragHoverCount, setDragHoverCount] = useState<number | null>(null);
  const [rescanning, setRescanning] = useState(false);
  const [runnerTaskState, setRunnerTaskState] = useState<{
    running: boolean;
    progress: string;
  }>({ running: false, progress: "" });
  const [runnerMounted, setRunnerMounted] = useState(false);

  useEffect(() => {
    if (activeTab === "runner" || runnerFiles.length > 0) {
      setRunnerMounted(true);
    }
  }, [activeTab, runnerFiles.length]);

  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number | null>(null);

  const notify = useCallback((message: string) => {
    setToast(message);
    if (toastTimer.current) {
      window.clearTimeout(toastTimer.current);
    }
    toastTimer.current = window.setTimeout(() => {
      setToast(null);
    }, 2600);
  }, []);

  const handleCheckUpdateNow = useCallback(
    async (force = true, probeAll = false) => {
      setCheckingUpdate(true);
      try {
        const rep = await checkAppUpdate(force, probeAll);
        setUpdateReport(rep);
        if (force) {
          if (rep.status === "update_available" && rep.latest_version) {
            notify(`发现新版本 v${rep.latest_version}（来源：${rep.matched_source_label ?? "更新源"}）`);
          } else if (rep.status === "up_to_date") {
            notify("当前已是最新版本");
          } else if (rep.status === "error" && rep.error_message) {
            notify(rep.error_message);
          }
        }
      } catch (err) {
        if (force) {
          notify(err instanceof Error ? err.message : "检查更新失败");
        }
      } finally {
        setCheckingUpdate(false);
      }
    },
    [notify]
  );

  useEffect(() => {
    let timer: number | null = null;
    void getUpdaterState()
      .then((st) => {
        setUpdaterState(st);
        if (st.config.auto_check_on_startup) {
          timer = window.setTimeout(() => {
            void checkAppUpdate(false, false)
              .then(setUpdateReport)
              .catch(() => {});
          }, 3000);
        }
      })
      .catch(() => {});
    return () => {
      if (timer) window.clearTimeout(timer);
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
      if (event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((prev) => !prev);
        return;
      }
      if (event.key.toLowerCase() === "j") {
        event.preventDefault();
        if (event.shiftKey) {
          void toggleAssistantFloatingWindow().catch(() => {});
        } else {
          setAssistantOpen((prev) => !prev);
        }
        return;
      }
      if (event.shiftKey && event.key.toLowerCase() === "h") {
        event.preventDefault();
        void toggleTelemetryHudWindow().catch(() => {});
        return;
      }
      if (event.key === "[") {
        event.preventDefault();
        handleGoBack();
        return;
      }
      if (event.key === "]") {
        event.preventDefault();
        handleGoForward();
        return;
      }
      if (!event.shiftKey && event.key >= "1" && event.key <= "6") {
        const idx = Number(event.key) - 1;
        const targetTab = TAB_SHORTCUTS[idx];
        if (targetTab) {
          event.preventDefault();
          navigateTab(targetTab);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [navigateTab, handleGoBack, handleGoForward]);

  const refreshSystemTelemetry = useCallback(async () => {
    setSystemLoading(true);
    try {
      const [health, act] = await Promise.all([
        getSystemHealth(),
        getActivityDashboard(),
      ]);
      setSystemHealth(health);
      setActivity(act);
    } catch {
      // Quietly degrade in preview
    } finally {
      setSystemLoading(false);
    }
  }, []);

  const runAutosave = useCallback(
    async (
      request: () => Promise<AutosaveSnapshot>,
      errorMessage: string,
      successMessage?: string
    ) => {
      if (autosaveInFlight.current) return;
      autosaveInFlight.current = true;
      setAutosaveLoading(true);
      try {
        setAutosaveSnapshot(await request());
        if (successMessage) notify(successMessage);
      } catch (err) {
        notify(err instanceof Error ? err.message : errorMessage);
      } finally {
        autosaveInFlight.current = false;
        setAutosaveLoading(false);
      }
    },
    [notify]
  );

  const refreshAutosave = useCallback(
    () => runAutosave(getAutosaveStatus, "读取自动保存状态失败"),
    [runAutosave]
  );

  const refreshDiscovery = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setLoadingDiscovery(true);
    try {
      const [apps, linked] = await Promise.all([
        discoverLocalApps(),
        detectLinkedAccountTools(),
      ]);
      setDiscoveredApps(apps);
      setLinkedTools(linked);
    } catch (err) {
      notify(err instanceof Error ? err.message : "应用扫描失败");
    } finally {
      setLoadingDiscovery(false);
    }
  }, [notify]);

  const refreshAll = useCallback(async () => {
    try {
      const [
        reg,
        ext,
        rts,
        mkt,
        paths,
        rawProfiles,
        apps,
        linked,
        health,
        act,
        fonts,
        bridge,
        asstCfg,
      ] = await Promise.all([
        listPlugins(),
        listExternalTools(),
        listRuntimes(),
        getMarketplaceIndex(),
        getAppPaths(),
        listLaunchProfiles(),
        discoverLocalApps(),
        detectLinkedAccountTools(),
        getSystemHealth(),
        getActivityDashboard(),
        getFontShelf(true),
        getAipBridgeStatus(),
        getAssistantConfig(),
      ]);
      setRegistry(reg);
      setExternalTools(ext);
      setRuntimes(rts);
      setMarketplace(mkt);
      setAppPaths(paths);
      const mappedProfiles = rawProfiles.map(fromBackendProfile);
      setLaunchProfiles(mappedProfiles);
      setSavedProfileIds(new Set(mappedProfiles.map((p) => p.id)));
      setDiscoveredApps(apps);
      setLinkedTools(linked);
      setSystemHealth(health);
      setActivity(act);
      setFontShelf(fonts);
      setAipBridgeStatus(bridge);
      setAssistantConfig(asstCfg);
      setSelectedPluginId(
        (selected) => selected ?? reg.plugins[0]?.manifest.id ?? null
      );
    } catch (err) {
      notify(err instanceof Error ? err.message : "初始化失败");
    }
  }, [notify]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  useEffect(() => {
    void refreshAutosave();
  }, [refreshAutosave]);

  // Periodic 60-second system telemetry & creative activity heartbeat (desktop only)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const timer = window.setInterval(() => {
      void Promise.all([
        getSystemHealth().then(setSystemHealth),
        sampleCreativeActivity(60, true).then(setActivity),
      ]).catch(() => undefined);
    }, 60_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | null = null;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter") {
          setDragHoverCount(payload.paths.length);
        } else if (payload.type === "leave") {
          setDragHoverCount(null);
        } else if (payload.type === "drop") {
          setDragHoverCount(null);
          const paths = payload.paths;
          if (paths.length > 0) {
            setDroppedFiles(paths);
            setRunnerFiles((prev) =>
              activeTab === "runner"
                ? Array.from(new Set([...prev, ...paths]))
                : paths
            );
            notify(`已载入 ${paths.length} 个文件`);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, [activeTab, notify]);

  const handleRescan = useCallback(async () => {
    setRescanning(true);
    try {
      const updated = await rescanPlugins();
      setRegistry(updated);
      notify(`已扫描 ${updated.plugins.length} 个插件`);
    } catch (err) {
      notify(err instanceof Error ? err.message : "扫描插件目录失败");
    } finally {
      setRescanning(false);
    }
  }, [notify]);

  const handleOpenPlugin = useCallback(
    (pluginId: string, files?: string[]) => {
      if (pluginId === "env-launcher-preview") {
        navigate({ tab: "ai", aiSub: "launcher" });
        return;
      }
      setSelectedPluginId(pluginId);
      if (files && files.length > 0) {
        setRunnerFiles(files);
      }
      navigate({ tab: "runner" });
    },
    [navigate]
  );

  const handleOpenUserPlugins = useCallback(async () => {
    if (!appPaths) return;
    try {
      await openPathInOs(appPaths.user_plugins_dir);
    } catch (err) {
      notify(err instanceof Error ? err.message : "无法打开插件目录");
    }
  }, [appPaths, notify]);

  const handleLaunchExternalFromPalette = useCallback(
    async (toolId: string, name: string) => {
      try {
        await launchExternalTool(toolId);
        notify(`已启动 ${name}`);
      } catch (err) {
        notify(err instanceof Error ? err.message : "启动失败");
      }
    },
    [notify]
  );

  // Rest Reminder handlers
  const handleRecordRestBreak = async () => {
    try {
      const next = await recordRestBreak();
      setActivity(next);
      notify("已记录休息并重置连续专注计时");
    } catch (err) {
      notify(err instanceof Error ? err.message : "记录休息失败");
    }
  };

  const handleSaveRestSettings = async (
    enabled: boolean,
    intervalMinutes: number
  ) => {
    try {
      const next = await saveRestReminderSettings(enabled, intervalMinutes);
      setActivity(next);
      notify(
        enabled ? `已设为每 ${intervalMinutes} 分钟提醒休息` : "已暂停休息提醒"
      );
    } catch (err) {
      notify(err instanceof Error ? err.message : "更新提醒设置失败");
    }
  };

  // Autosave handlers
  const handleToggleAutosaveVerify = (
    doc: AutosaveDocumentView,
    verified: boolean
  ) => runAutosave(
    () => markAutosaveReopenVerified(doc.path, doc.disk_modified_at ?? null, verified),
    "更新核验状态失败",
    verified ? `已标记「${doc.file_name}」重开核验` : "已撤销重开核验"
  );

  const handleSaveAutosaveGuardConfig = (
    enabled: boolean,
    intervalMinutes: number,
    onlySavedDocuments: boolean
  ) => runAutosave(
    () => saveAutosaveGuardConfig(enabled, intervalMinutes, onlySavedDocuments),
    "更新自动保存配置失败",
    enabled
      ? `已保存守护周期，每 ${intervalMinutes} 分钟`
      : "已保存暂停守护设置"
  );

  const handleToggleTelemetryHud = async () => {
    try {
      const opened = await toggleTelemetryHudWindow();
      notify(opened ? "已开启桌面设备监测悬浮条" : "已隐藏桌面设备监测悬浮条");
    } catch (err) {
      notify(err instanceof Error ? err.message : "切换悬浮监测失败");
    }
  };

  const handlePopOutAssistantWindow = async () => {
    try {
      const opened = await toggleAssistantFloatingWindow();
      if (opened) {
        setAssistantOpen(false);
        notify("已弹出独立桌面常驻 AI 悬浮窗");
      } else {
        notify("已隐藏独立桌面 AI 悬浮窗");
      }
    } catch (err) {
      notify(err instanceof Error ? err.message : "弹出独立悬浮窗失败");
    }
  };

  // Font Shelf & .aip Bridge handlers
  const handleAddFontFolder = async () => {
    try {
      const selected = await pickSinglePathDialog(true);
      if (!selected) return;
      const updated = await addFontFolder(selected);
      setFontShelf(updated);
      notify("已添加本地字体目录");
    } catch (err) {
      notify(err instanceof Error ? err.message : "添加字体目录失败");
    }
  };

  const handleRemoveFontFolder = async (folderPath: string) => {
    try {
      const updated = await removeFontFolder(folderPath);
      setFontShelf(updated);
      notify("已移除本地字体目录");
    } catch (err) {
      notify(err instanceof Error ? err.message : "移除字体目录失败");
    }
  };

  const handleCreateFontGroup = async (name: string) => {
    try {
      const updated = await createFontGroup(name);
      setFontShelf(updated);
      notify(`已创建分组「${name}」`);
    } catch (err) {
      notify(err instanceof Error ? err.message : "创建分组失败");
    }
  };

  const handleUpdateFontLicenseTag = async (
    font: FontAsset,
    licenseTag: FontLicenseTag
  ) => {
    try {
      const updated = await updateFontMetadata(
        font.id,
        licenseTag,
        font.groups,
        font.notes ?? null
      );
      setFontShelf(updated);
      notify(`已更新「${font.family}」授权状态`);
    } catch (err) {
      notify(err instanceof Error ? err.message : "更新授权状态失败");
    }
  };

  const handleToggleFontTempActivation = async (
    fontId: string,
    active: boolean
  ) => {
    try {
      const updated = await toggleFontTempActivation(fontId, active);
      setFontShelf(updated);
      const bridge = await getAipBridgeStatus();
      setAipBridgeStatus(bridge);
      notify(active ? "已在当前会话临时激活字体" : "已停用临时激活字体");
    } catch (err) {
      notify(err instanceof Error ? err.message : "临时激活操作失败");
    }
  };

  const handleExportGlyphIndex = async () => {
    setSyncingGlyphIndex(true);
    try {
      const doc = await exportFontGlyphIndex(true);
      const bridge = await getAipBridgeStatus();
      setAipBridgeStatus(bridge);
      notify(`已同步 ${doc.fonts.length} 款字体至共享字形索引`);
    } catch (err) {
      notify(err instanceof Error ? err.message : "导出字形索引失败");
    } finally {
      setSyncingGlyphIndex(false);
    }
  };

  const handleRefreshAipBridge = async () => {
    try {
      const bridge = await getAipBridgeStatus();
      setAipBridgeStatus(bridge);
      notify("已刷新 Illustrator 插件桥接状态");
    } catch (err) {
      notify(err instanceof Error ? err.message : "刷新桥接状态失败");
    }
  };

  // Assistant config handler
  const handleSaveAssistantConfig = async (update: AssistantConfigUpdate) => {
    const updated = await saveAssistantConfig(update);
    setAssistantConfig(updated);
  };

  // Environment launcher handlers
  const syncProfilesFromBackend = useCallback(
    (rawList: ReturnType<typeof toBackendProfile>[]) => {
      const saved = rawList.map(fromBackendProfile);
      setSavedProfileIds(new Set(saved.map((p) => p.id)));
      setLaunchProfiles((prev) => {
        const savedMap = new Map(saved.map((p) => [p.id, p]));
        const unsavedDrafts = prev.filter((p) => !savedMap.has(p.id));
        return [...saved, ...unsavedDrafts];
      });
    },
    []
  );

  const handleSaveProfile = async (profile: AppLaunchProfile) => {
    const updated = await saveLaunchProfile(toBackendProfile(profile));
    syncProfilesFromBackend(updated);
    notify(`已保存「${profile.name}」`);
  };

  const handleDeleteProfile = async (profileId: string) => {
    const updated = await deleteLaunchProfile(profileId);
    const saved = updated.map(fromBackendProfile);
    setSavedProfileIds(new Set(saved.map((p) => p.id)));
    setLaunchProfiles((prev) => {
      const savedIds = new Set(saved.map((p) => p.id));
      const drafts = prev.filter(
        (p) => p.id !== profileId && !savedIds.has(p.id)
      );
      return [...saved, ...drafts];
    });
    notify("已删除配置");
  };

  const handlePreflightProfile = async (profile: AppLaunchProfile) => {
    return preflightLaunchProfile(toBackendProfile(profile));
  };

  const handleLaunchProfile = async (
    profile: AppLaunchProfile,
    approveHookFingerprint?: string | null
  ) => {
    const updated = await saveLaunchProfile(toBackendProfile(profile));
    syncProfilesFromBackend(updated);
    const receipt = await executeLaunchProfile(
      profile.id,
      approveHookFingerprint
    );
    notify(`已启动「${profile.name}」`);
    return receipt;
  };

  const handleBrowseLauncherApp = async (profileId: string) => {
    try {
      const selected = await pickSinglePathDialog(false);
      if (!selected) return;
      setLaunchProfiles((prev) =>
        prev.map((p) =>
          p.id === profileId
            ? {
                ...p,
                appPath: selected,
                appKind: selected.endsWith(".app")
                  ? "macos_app"
                  : selected.toLowerCase().endsWith(".exe")
                  ? "windows_exe"
                  : "cli",
              }
            : p
        )
      );
    } catch (err) {
      notify(err instanceof Error ? err.message : "选择应用路径失败");
    }
  };

  const handleBrowseLauncherHook = async (profileId: string) => {
    try {
      const selected = await pickSinglePathDialog(false);
      if (!selected) return;
      setLaunchProfiles((prev) =>
        prev.map((p) =>
          p.id === profileId ? { ...p, preLaunchHook: selected } : p
        )
      );
    } catch (err) {
      notify(err instanceof Error ? err.message : "选择文件失败");
    }
  };

  const handleBrowseIsolatedDir = async (profileId: string) => {
    try {
      const selected = await pickSinglePathDialog(true);
      if (!selected) return;
      setLaunchProfiles((prev) =>
        prev.map((p) =>
          p.id === profileId ? { ...p, isolatedDataDir: selected } : p
        )
      );
    } catch (err) {
      notify(err instanceof Error ? err.message : "选择目录失败");
    }
  };

  const handleDetectPublicIp = async () => {
    const hint = await probePublicIpTimezone();
    const regionPart = [hint.country, hint.city].filter(Boolean).join(" · ");
    return {
      ip: hint.ip,
      suggestedTimezone: hint.timezone,
      countryOrCity: regionPart || undefined,
    };
  };

  const enabledCount = registry.plugins.filter((p) => p.enabled).length;
  const externalInstalledCount = externalTools.filter((t) =>
    Boolean(t.detected)
  ).length;
  const runtimesReadyCount = runtimes.filter((r) => Boolean(r.detected)).length;
  const savedProfileCount = useMemo(
    () => savedProfileIds.size,
    [savedProfileIds]
  );
  const autosaveTrackedCount = autosaveSnapshot?.summary.total ?? 0;
  const availableUpdateVersion =
    updateReport?.status === "update_available"
      ? updateReport.latest_version ?? null
      : null;
  const activePlatform = systemHealth?.platform ?? appPaths?.platform;

  return (
    <div className="apple-window flex h-full w-full overflow-hidden text-[var(--ink-primary)]">
      {/* Floating Liquid Glass Sidebar */}
      <Sidebar
        platform={activePlatform}
        activeTab={activeTab}
        onSelectTab={navigateTab}
        onOpenCommandPalette={() => setPaletteOpen(true)}
        enabledCount={enabledCount}
        autosaveCount={autosaveTrackedCount}
        launcherProfilesCount={savedProfileCount}
        externalInstalledCount={externalInstalledCount}
        loadErrorCount={registry.load_errors.length}
        isTaskRunning={runnerTaskState.running}
        shouldRestRemind={activity.rest_reminder.should_remind}
        appPaths={appPaths}
        onOpenUserPlugins={() => void handleOpenUserPlugins()}
        onRescan={() => void handleRescan()}
        rescanning={rescanning}
        appVersion={updaterState?.current_version ?? "2.0.0"}
        hasAvailableUpdate={Boolean(availableUpdateVersion || updaterState?.aip_sync.needs_attention)}
        onOpenUpdates={() => navigate({ tab: "extensions", extensionsSub: "updates" })}
      />

      {/* Right Content Canvas */}
      <div className="relative flex min-w-0 flex-1 flex-col overflow-hidden">
        <TopBar
          platform={activePlatform}
          location={activeLoc}
          canGoBack={canGoBack}
          canGoForward={canGoForward}
          onGoBack={handleGoBack}
          onGoForward={handleGoForward}
          isTaskRunning={runnerTaskState.running}
          runningProgress={runnerTaskState.progress}
          droppedFilesCount={droppedFiles.length}
          themeMode={themeMode}
          onChangeThemeMode={setThemeMode}
          onSelectTab={navigateTab}
          assistantOpen={assistantOpen}
          onToggleAssistant={() => setAssistantOpen((v) => !v)}
          onToggleTelemetryHud={() => void handleToggleTelemetryHud()}
          availableUpdateVersion={availableUpdateVersion}
          onOpenUpdates={() => navigate({ tab: "extensions", extensionsSub: "updates" })}
        />

        <main className="relative flex-1 overflow-y-auto">
          <div className="mx-auto w-full max-w-[860px] px-7 pt-2 pb-12">
            {appPaths && appPaths.recovery_backups.length > 0 && (
              <div
                role="alert"
                className="mb-5 flex items-start gap-2.5 rounded-[12px] border border-[var(--apple-orange-border)] bg-[var(--apple-orange-soft)] px-4 py-3 text-[12.5px] text-[var(--apple-orange)]"
              >
                <AlertTriangle
                  className="mt-0.5 h-4 w-4 shrink-0"
                  strokeWidth={1.8}
                />
                <div className="space-y-1">
                  {appPaths.recovery_backups.map((backup) => (
                    <p key={backup}>
                      配置文件异常，已恢复默认状态；原文件备份于{" "}
                      <code className="font-mono text-[11.5px]">{backup}</code>
                    </p>
                  ))}
                </div>
              </div>
            )}

            {activeTab === "workbench" && (
              <motion.div
                key="workbench"
                initial={{ opacity: 0, y: 5 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                <WorkbenchPage
                  plugins={registry.plugins}
                  droppedFiles={droppedFiles}
                  systemHealth={systemHealth}
                  systemLoading={systemLoading}
                  activity={activity}
                  autosaveTrackedCount={autosaveTrackedCount}
                  savedProfileCount={savedProfileCount}
                  externalInstalledCount={externalInstalledCount}
                  externalTotalCount={externalTools.length}
                  runtimesReadyCount={runtimesReadyCount}
                  runtimesTotalCount={runtimes.length}
                  onRefreshSystem={() => void refreshSystemTelemetry()}
                  onToggleTelemetryHud={() => void handleToggleTelemetryHud()}
                  onRecordRestBreak={() => void handleRecordRestBreak()}
                  onSaveRestSettings={(enabled, interval) =>
                    void handleSaveRestSettings(enabled, interval)
                  }
                  onSetDroppedFiles={setDroppedFiles}
                  onOpenPlugin={handleOpenPlugin}
                  onNavigate={navigate}
                  onNotify={notify}
                />
              </motion.div>
            )}

            {activeTab === "design" && (
              <motion.div
                key="design"
                initial={{ opacity: 0, y: 5 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                <Suspense
                  fallback={
                    <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
                      正在载入设计工具…
                    </div>
                  }
                >
                  <DesignHubPage
                    platform={activePlatform}
                    subTab={activeLoc.designSub ?? lastDesignSub}
                    onChangeSubTab={(designSub) =>
                      navigate({ tab: "design", designSub })
                    }
                    autosaveSnapshot={autosaveSnapshot}
                    autosaveLoading={autosaveLoading}
                    onRefreshAutosave={() => void refreshAutosave()}
                    onToggleAutosaveVerify={(doc, v) =>
                      void handleToggleAutosaveVerify(doc, v)
                    }
                    onSaveAutosaveGuardConfig={(en, mins, onlySaved) =>
                      void handleSaveAutosaveGuardConfig(en, mins, onlySaved)
                    }
                    fontShelf={fontShelf}
                    onAddFontFolder={() => void handleAddFontFolder()}
                    onRemoveFontFolder={(f) => void handleRemoveFontFolder(f)}
                    onCreateFontGroup={(name) => void handleCreateFontGroup(name)}
                    onUpdateFontLicenseTag={(font, tag) =>
                      void handleUpdateFontLicenseTag(font, tag)
                    }
                    onToggleFontTempActivation={(id, active) =>
                      void handleToggleFontTempActivation(id, active)
                    }
                    onExportGlyphIndex={() => void handleExportGlyphIndex()}
                    onRefreshAipBridge={() => void handleRefreshAipBridge()}
                    aipBridgeStatus={aipBridgeStatus}
                    syncingGlyphIndex={syncingGlyphIndex}
                    onSendFilesToRunner={(files, preferredPluginId) => {
                      setRunnerFiles(files);
                      if (preferredPluginId) {
                        setSelectedPluginId(preferredPluginId);
                      }
                      navigate({ tab: "runner" });
                    }}
                    onNotify={notify}
                  />
                </Suspense>
              </motion.div>
            )}

            {activeTab === "ai" && (
              <motion.div
                key="ai"
                initial={{ opacity: 0, y: 5 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                <Suspense
                  fallback={
                    <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
                      正在载入环境启动…
                    </div>
                  }
                >
                  <AiHubPage
                    platform={activePlatform}
                    profiles={launchProfiles}
                    savedProfileIds={savedProfileIds}
                    focusedProfileId={focusedProfileId ?? undefined}
                    discoveredApps={discoveredApps}
                    linkedTools={linkedTools}
                    loadingDiscovery={loadingDiscovery}
                    onChangeProfiles={setLaunchProfiles}
                    onSaveProfile={handleSaveProfile}
                    onDeleteProfile={handleDeleteProfile}
                    onPreflightProfile={handlePreflightProfile}
                    onLaunchProfile={handleLaunchProfile}
                    onRefreshDiscovery={() => void refreshDiscovery()}
                    onBrowseApp={(id) => void handleBrowseLauncherApp(id)}
                    onBrowseHook={(id) => void handleBrowseLauncherHook(id)}
                    onBrowseIsolatedDir={(id) =>
                      void handleBrowseIsolatedDir(id)
                    }
                    onDetectPublicIp={handleDetectPublicIp}
                    onOpenAssistant={() => setAssistantOpen(true)}
                  />
                </Suspense>
              </motion.div>
            )}

            {runnerMounted && (
              <div hidden={activeTab !== "runner"}>
                <Suspense
                  fallback={
                    <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
                      正在载入插件运行器…
                    </div>
                  }
                >
                  <PluginRunnerPage
                    plugins={registry.plugins}
                    selectedPluginId={selectedPluginId}
                    onSelectPlugin={setSelectedPluginId}
                    inputFiles={runnerFiles}
                    onSetInputFiles={setRunnerFiles}
                    onRegistryUpdated={setRegistry}
                    onTaskStateChange={setRunnerTaskState}
                    onNotify={notify}
                  />
                </Suspense>
              </div>
            )}

            {activeTab === "external" && (
              <motion.div
                key="external"
                initial={{ opacity: 0, y: 5 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                <Suspense
                  fallback={
                    <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
                      正在载入外部工具…
                    </div>
                  }
                >
                  <ExternalHubPage
                    tools={externalTools}
                    onToolsUpdated={setExternalTools}
                    onNotify={notify}
                  />
                </Suspense>
              </motion.div>
            )}

            {activeTab === "extensions" && (
              <motion.div
                key="extensions"
                initial={{ opacity: 0, y: 5 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                <Suspense
                  fallback={
                    <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
                      正在载入扩展与引擎…
                    </div>
                  }
                >
                  <ExtensionsHubPage
                    subTab={activeLoc.extensionsSub ?? lastExtensionsSub}
                    onChangeSubTab={(extensionsSub) =>
                      navigate({ tab: "extensions", extensionsSub })
                    }
                    registry={registry}
                    marketplace={marketplace}
                    runtimes={runtimes}
                    appPaths={appPaths}
                    onRegistryUpdated={setRegistry}
                    onRuntimesUpdated={setRuntimes}
                    onRescan={() => void handleRescan()}
                    onOpenPlugin={(id) => handleOpenPlugin(id)}
                    onOpenUserPlugins={() => void handleOpenUserPlugins()}
                    updaterState={updaterState}
                    updateReport={updateReport}
                    checkingUpdate={checkingUpdate}
                    onCheckUpdateNow={handleCheckUpdateNow}
                    onUpdaterStateChanged={setUpdaterState}
                    onNotify={notify}
                  />
                </Suspense>
              </motion.div>
            )}
          </div>
        </main>
      </div>

      <DropOverlay
        visible={dragHoverCount !== null}
        hoveredCount={dragHoverCount ?? 0}
      />

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        platform={activePlatform}
        plugins={registry.plugins}
        launchProfiles={launchProfiles}
        externalTools={externalTools}
        resolvedTheme={resolvedTheme}
        hasAppPaths={Boolean(appPaths)}
        onNavigate={navigate}
        onOpenPlugin={(id) => handleOpenPlugin(id)}
        onSelectProfile={(profileId) => {
          setFocusedProfileId(profileId);
          navigate({ tab: "ai", aiSub: "launcher" });
        }}
        onLaunchExternalTool={(toolId, name) =>
          void handleLaunchExternalFromPalette(toolId, name)
        }
        onRescan={() => void handleRescan()}
        onOpenUserPlugins={() => void handleOpenUserPlugins()}
        onChangeThemeMode={setThemeMode}
        onCopyCalcResult={(value) => {
          void (async () => {
            try {
              if (isTauriRuntime()) {
                await copyClipboardText(value);
              } else {
                await navigator.clipboard.writeText(value);
              }
              notify(`已复制计算结果：${value}`);
            } catch {
              notify(`计算结果：${value}`);
            }
          })();
        }}
        onQuickAction={(action) => {
          void (async () => {
            try {
              if (action === "pick_color") {
                const swatches = await pickScreenColor();
                const latest = swatches[0];
                if (latest) {
                  await copyClipboardText(latest.hex).catch(() => {});
                  notify(
                    `取色完成：${latest.hex} · ${latest.cmyk_css}（已复制 HEX）`
                  );
                } else {
                  notify("取色已取消");
                }
              } else if (action === "screen_ocr") {
                const scan = await captureScreenOcr();
                if (scan?.text) {
                  await copyClipboardText(scan.text).catch(() => {});
                  notify(
                    `识字完成（${scan.text.length} 字），结果已复制到剪贴板`
                  );
                } else {
                  navigate({ tab: "design", designSub: "toolkit" });
                }
              } else if (action === "toggle_keep_awake") {
                const active = await toggleKeepAwake();
                notify(active ? "已开启防休眠保护" : "已关闭防休眠保护");
              } else if (action === "toggle_ai_float") {
                await toggleAssistantFloatingWindow();
              } else if (action === "toggle_hud") {
                await toggleTelemetryHudWindow();
              } else if (action === "create_shortcut") {
                const status = await createDesktopShortcut();
                notify(`已创建桌面快捷方式：${status.shortcut_path}`);
              }
            } catch (err) {
              notify(
                err instanceof Error ? err.message : "快捷动作执行失败"
              );
            }
          })();
        }}
      />

      <AnimatePresence>
        {assistantOpen && (
          <Suspense fallback={null}>
            <AssistantDrawer
              mode={assistantSurfaceMode}
              open={assistantOpen}
              pageContextLabel={
                activeTab === "workbench"
                  ? "工作台"
                  : activeTab === "design"
                    ? activeLoc.designSub === "autosave"
                      ? "自动保存"
                      : activeLoc.designSub === "fonts"
                        ? "字体管理"
                        : activeLoc.designSub === "toolkit"
                          ? "效率百宝箱"
                          : "转曲还原"
                    : activeTab === "ai"
                      ? "环境启动"
                      : activeTab === "runner"
                        ? "插件运行"
                        : activeTab === "external"
                          ? "外部工具"
                          : "扩展与引擎"
              }
              config={assistantConfig}
              onSaveConfig={handleSaveAssistantConfig}
              onClose={() => setAssistantOpen(false)}
              onToggleSurfaceMode={() =>
                setAssistantSurfaceMode((m) =>
                  m === "docked" ? "compact" : "docked"
                )
              }
              onPopOutWindow={() => void handlePopOutAssistantWindow()}
              onNotify={notify}
            />
          </Suspense>
        )}
      </AnimatePresence>

      <AnimatePresence>
        {toast && (
          <motion.div
            role="status"
            aria-live="polite"
            initial={{ opacity: 0, y: 10, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 8, scale: 0.96 }}
            transition={{ type: "spring", stiffness: 460, damping: 34 }}
            className="apple-glass-pill fixed right-6 bottom-5 flex items-center gap-2 px-4 py-2 text-[12.5px] font-medium text-[var(--ink-primary)]"
            style={{
              zIndex: "var(--z-toast)",
              boxShadow: "var(--shadow-floating)",
            }}
          >
            <CheckCircle2
              className="h-3.5 w-3.5 shrink-0 text-[var(--apple-green)]"
              strokeWidth={2.2}
            />
            <span>{toast}</span>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
