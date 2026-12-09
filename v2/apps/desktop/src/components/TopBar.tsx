import {
  Activity,
  ArrowUpCircle,
  ChevronLeft,
  ChevronRight,
  FileStack,
  Monitor,
  Moon,
  Sparkles,
  Sun,
} from "lucide-react";
import { LayoutGroup, motion } from "motion/react";
import type { ThemeMode } from "../lib/theme";
import { commandShortcut } from "../lib/shortcuts";
import type { NavLocation, NavTab } from "../types/plugin";

interface TopBarProps {
  platform?: string;
  location: NavLocation;
  canGoBack: boolean;
  canGoForward: boolean;
  onGoBack: () => void;
  onGoForward: () => void;
  isTaskRunning: boolean;
  runningProgress: string;
  droppedFilesCount: number;
  themeMode: ThemeMode;
  onChangeThemeMode: (mode: ThemeMode) => void;
  onSelectTab: (tab: NavTab) => void;
  assistantOpen: boolean;
  onToggleAssistant: () => void;
  onToggleTelemetryHud: () => void;
  availableUpdateVersion?: string | null;
  onOpenUpdates: () => void;
}

const TAB_TITLES: Record<NavTab, string> = {
  workbench: "工作台",
  design: "设计辅助",
  ai: "AI 效率",
  runner: "插件运行",
  external: "外部工具",
  extensions: "扩展与引擎",
};

const SUB_TITLES: Record<string, string> = {
  autosave: "自动保存",
  fonts: "字体管理",
  recovery: "转曲还原",
  toolkit: "效率百宝箱",
  launcher: "环境启动",
  assistant: "智能助手",
  plugins: "插件管理",
  runtimes: "引擎管理",
  updates: "软件更新",
};

const THEME_MODES: { mode: ThemeMode; label: string; icon: typeof Sun }[] = [
  { mode: "light", label: "浅色", icon: Sun },
  { mode: "system", label: "自动", icon: Monitor },
  { mode: "dark", label: "深色", icon: Moon },
];

export function TopBar({
  platform,
  location,
  canGoBack,
  canGoForward,
  onGoBack,
  onGoForward,
  isTaskRunning,
  runningProgress,
  droppedFilesCount,
  themeMode,
  onChangeThemeMode,
  onSelectTab,
  assistantOpen,
  onToggleAssistant,
  onToggleTelemetryHud,
  availableUpdateVersion,
  onOpenUpdates,
}: TopBarProps) {
  const activeSubKey =
    location.tab === "design"
      ? location.designSub
      : location.tab === "ai"
      ? location.aiSub
      : location.tab === "extensions"
      ? location.extensionsSub
      : undefined;
  const subTitle = activeSubKey ? SUB_TITLES[activeSubKey] : undefined;

  return (
    <header
      data-tauri-drag-region
      className="sticky top-0 flex h-[56px] shrink-0 items-center select-none"
      style={{
        zIndex: "var(--z-topbar)",
        background:
          "linear-gradient(180deg, var(--bg-canvas) 68%, transparent 100%)",
      }}
    >
      <div className="mx-auto flex w-full max-w-[860px] items-center justify-between gap-4 px-7">
        {/* Left: Floating Liquid Glass < > History Pill + Crisp View Title */}
        <div className="flex min-w-0 items-center gap-3.5">
          <div className="apple-glass-pill inline-flex h-[32px] items-center px-1">
            <button
              type="button"
              disabled={!canGoBack}
              onClick={onGoBack}
              aria-label="返回"
              className="flex h-[26px] w-[28px] items-center justify-center rounded-full text-[var(--ink-primary)] transition-colors hover:bg-[var(--bg-row-hover)] disabled:opacity-30"
            >
              <ChevronLeft className="h-[16px] w-[16px]" strokeWidth={1.9} />
            </button>
            <span
              aria-hidden="true"
              className="h-3.5 w-[0.5px] bg-[var(--divider)]"
            />
            <button
              type="button"
              disabled={!canGoForward}
              onClick={onGoForward}
              aria-label="前进"
              className="flex h-[26px] w-[28px] items-center justify-center rounded-full text-[var(--ink-primary)] transition-colors hover:bg-[var(--bg-row-hover)] disabled:opacity-30"
            >
              <ChevronRight className="h-[16px] w-[16px]" strokeWidth={1.9} />
            </button>
          </div>

          <div className="flex min-w-0 items-baseline gap-2">
            <h1 className="truncate text-[16px] font-semibold tracking-[-0.015em] text-[var(--ink-primary)]">
              {TAB_TITLES[location.tab]}
            </h1>
            {subTitle && (
              <span className="truncate text-[13px] font-medium text-[var(--ink-muted)]">
                · {subTitle}
              </span>
            )}
          </div>
        </div>

        {/* Right: Live Status Pills + Floating Liquid Glass Appearance Switcher */}
        <div className="flex shrink-0 items-center gap-2">
          {availableUpdateVersion && (
            <button
              type="button"
              onClick={onOpenUpdates}
              title="查看新版本并更新"
              className="apple-glass-pill apple-glass-pill-btn inline-flex h-[32px] items-center gap-1.5 px-3 text-[12px] font-medium text-[var(--apple-blue-ink)]"
            >
              <ArrowUpCircle className="h-3.5 w-3.5 text-[var(--apple-blue)]" strokeWidth={2} />
              <span className="tabular-nums">v{availableUpdateVersion}</span>
            </button>
          )}

          {isTaskRunning && (
            <button
              type="button"
              onClick={() => onSelectTab("runner")}
              className="apple-glass-pill apple-glass-pill-btn inline-flex h-[32px] items-center gap-1.5 px-3 text-[12px] font-medium text-[var(--apple-blue-ink)]"
            >
              <span className="h-2 w-2 animate-pulse rounded-full bg-[var(--apple-blue)]" />
              <span className="tabular-nums">执行中 {runningProgress}</span>
            </button>
          )}

          {droppedFilesCount > 0 && location.tab !== "workbench" && (
            <button
              type="button"
              onClick={() => onSelectTab("workbench")}
              className="apple-glass-pill apple-glass-pill-btn inline-flex h-[32px] items-center gap-1.5 px-3 text-[12px] font-medium text-[var(--ink-primary)]"
            >
              <FileStack
                className="h-3.5 w-3.5 text-[var(--apple-blue)]"
                strokeWidth={1.8}
              />
              <span className="tabular-nums">{droppedFilesCount}</span>
            </button>
          )}

          <button
            type="button"
            onClick={onToggleTelemetryHud}
            title="开启 / 隐藏桌面设备监测悬浮条"
            aria-label="桌面设备监测悬浮条"
            className="apple-glass-pill apple-glass-pill-btn inline-flex h-[32px] items-center gap-1.5 px-2.5 text-[12px] font-medium text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
          >
            <Activity className="h-3.5 w-3.5 text-[var(--apple-green)]" strokeWidth={1.9} />
            <span className="hidden sm:inline">悬浮监测</span>
          </button>

          <button
            type="button"
            onClick={onToggleAssistant}
            title={`智能助手 (${commandShortcut("J", platform)})`}
            aria-label="打开智能助手"
            aria-pressed={assistantOpen}
            className={`apple-glass-pill apple-glass-pill-btn inline-flex h-[32px] items-center gap-1.5 px-3 text-[12px] font-medium transition-colors ${
              assistantOpen
                ? "!bg-[var(--apple-blue)] !text-white"
                : "text-[var(--ink-primary)]"
            }`}
          >
            <Sparkles
              className={`h-3.5 w-3.5 ${
                assistantOpen ? "text-white" : "text-[var(--apple-blue)]"
              }`}
              strokeWidth={1.9}
            />
            <span>助手</span>
          </button>

          <LayoutGroup id="apple-theme-pill">
            <div
              role="radiogroup"
              aria-label="外观模式"
              className="apple-glass-pill inline-flex h-[32px] items-center gap-0.5 p-[3px]"
            >
              {THEME_MODES.map(({ mode, label, icon: Icon }) => {
                const selected = themeMode === mode;
                return (
                  <button
                    key={mode}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    aria-label={label}
                    title={label}
                    onClick={() => onChangeThemeMode(mode)}
                    className={`relative flex h-[24px] w-[28px] items-center justify-center rounded-full transition-colors outline-none ${
                      selected
                        ? "text-white"
                        : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                    }`}
                  >
                    {selected && (
                      <motion.span
                        layoutId="apple-theme-active"
                        transition={{
                          type: "spring",
                          stiffness: 480,
                          damping: 34,
                        }}
                        className="absolute inset-0 rounded-full bg-[var(--apple-blue)]"
                        style={{
                          boxShadow: "0 1px 4px rgba(0, 122, 255, 0.36)",
                        }}
                      />
                    )}
                    <Icon
                      className="relative z-10 h-[13px] w-[13px]"
                      strokeWidth={1.9}
                    />
                  </button>
                );
              })}
            </div>
          </LayoutGroup>
        </div>
      </div>
    </header>
  );
}
