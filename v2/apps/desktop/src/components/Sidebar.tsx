import {
  Blocks,
  Box,
  FolderOpen,
  LayoutGrid,
  PenTool,
  Play,
  RefreshCw,
  Search,
  Sparkles,
} from "lucide-react";
import { motion } from "motion/react";
import { isTauriRuntime } from "../lib/tauri";
import { commandShortcut } from "../lib/shortcuts";
import type { AppPathsInfo, NavTab } from "../types/plugin";
import { AppleIconBadge, type AppleBadgeTone } from "./AppleIconBadge";

interface SidebarProps {
  platform?: string;
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  onOpenCommandPalette: () => void;
  enabledCount: number;
  autosaveCount: number;
  launcherProfilesCount: number;
  externalInstalledCount: number;
  loadErrorCount: number;
  isTaskRunning: boolean;
  shouldRestRemind: boolean;
  appPaths: AppPathsInfo | null;
  onOpenUserPlugins: () => void;
  onRescan: () => void;
  rescanning: boolean;
  appVersion: string;
  hasAvailableUpdate: boolean;
  onOpenUpdates: () => void;
}

const NAV_ITEMS: {
  id: NavTab;
  label: string;
  tone: AppleBadgeTone;
  icon: typeof LayoutGrid;
}[] = [
  { id: "workbench", label: "工作台", tone: "blue", icon: LayoutGrid },
  { id: "design", label: "设计辅助", tone: "pink", icon: PenTool },
  { id: "ai", label: "AI 效率", tone: "indigo", icon: Sparkles },
  { id: "runner", label: "插件运行", tone: "orange", icon: Play },
  { id: "external", label: "外部工具", tone: "teal", icon: Box },
  { id: "extensions", label: "扩展与引擎", tone: "graphite", icon: Blocks },
];

export function Sidebar({
  platform,
  activeTab,
  onSelectTab,
  onOpenCommandPalette,
  enabledCount,
  autosaveCount,
  launcherProfilesCount,
  externalInstalledCount,
  loadErrorCount,
  isTaskRunning,
  shouldRestRemind,
  appPaths,
  onOpenUserPlugins,
  onRescan,
  rescanning,
  appVersion,
  hasAvailableUpdate,
  onOpenUpdates,
}: SidebarProps) {
  const isDesktop = isTauriRuntime();

  return (
    <div className="flex h-full w-[244px] shrink-0 p-3 pr-1.5 select-none">
      <aside
        aria-label="主导航栏"
        className="apple-glass-sidebar flex h-full w-full flex-col overflow-hidden px-3 pb-3"
      >
        {/* Window Drag Area + Native Traffic Light Clearance on macOS */}
        <div
          data-tauri-drag-region
          className={`flex shrink-0 items-center ${
            isDesktop ? "h-[42px]" : "h-[16px]"
          }`}
        />

        {/* Pill Search Trigger (macOS Settings style) */}
        <button
          type="button"
          onClick={onOpenCommandPalette}
          className="apple-search-pill mb-3.5 flex h-[32px] w-full shrink-0 items-center justify-between px-3 text-[13px] text-[var(--ink-secondary)]"
        >
          <span className="flex items-center gap-2">
            <Search
              className="h-[14px] w-[14px] text-[var(--ink-muted)]"
              strokeWidth={2}
            />
            <span>搜索</span>
          </span>
          <span className="font-mono text-[11px] text-[var(--ink-muted)]">
            {commandShortcut("K", platform)}
          </span>
        </button>

        {/* Primary Apple Settings Nav Rows (6 Focused Domains) */}
        <nav
          aria-label="功能导航"
          className="flex flex-1 flex-col gap-[3px] overflow-y-auto"
        >
          {NAV_ITEMS.map((item) => {
            const active = activeTab === item.id;
            let count: string | null = null;
            let isError = false;
            if (item.id === "workbench" && enabledCount > 0) {
              count = String(enabledCount);
            }
            if (item.id === "design" && autosaveCount > 0) {
              count = String(autosaveCount);
            }
            if (item.id === "ai" && launcherProfilesCount > 0) {
              count = String(launcherProfilesCount);
            }
            if (item.id === "external" && externalInstalledCount > 0) {
              count = String(externalInstalledCount);
            }
            if (item.id === "extensions" && loadErrorCount > 0) {
              count = String(loadErrorCount);
              isError = true;
            }

            return (
              <button
                key={item.id}
                type="button"
                aria-current={active ? "page" : undefined}
                onClick={() => onSelectTab(item.id)}
                className={`relative flex h-[34px] w-full items-center justify-between rounded-[10px] px-2 text-left text-[13px] transition-colors outline-none focus-visible:ring-2 focus-visible:ring-[var(--apple-blue)] ${
                  active
                    ? "font-medium text-white"
                    : "text-[var(--ink-primary)] hover:bg-[var(--bg-row-hover)]"
                }`}
              >
                {active && (
                  <motion.span
                    layoutId="apple-sidebar-active"
                    transition={{
                      type: "spring",
                      stiffness: 460,
                      damping: 35,
                      mass: 0.8,
                    }}
                    className="absolute inset-0 rounded-[10px] bg-[var(--apple-blue)]"
                    style={{
                      boxShadow:
                        "0 2px 8px -2px rgba(0, 122, 255, 0.48), inset 0 0.5px 0 rgba(255, 255, 255, 0.25)",
                    }}
                  />
                )}

                <span className="relative z-10 flex min-w-0 items-center gap-2.5">
                  <AppleIconBadge icon={item.icon} tone={item.tone} size="sm" />
                  <span className="truncate">{item.label}</span>
                </span>

                {item.id === "runner" && isTaskRunning ? (
                  <span
                    className={`relative z-10 h-2 w-2 animate-pulse rounded-full ${
                      active ? "bg-white" : "bg-[var(--apple-blue)]"
                    }`}
                  />
                ) : item.id === "workbench" && shouldRestRemind ? (
                  <span
                    title="建议休息"
                    className={`relative z-10 h-2 w-2 rounded-full ${
                      active ? "bg-white" : "bg-[var(--apple-orange)]"
                    }`}
                  />
                ) : (
                  count && (
                    <span
                      className={`tabular-nums relative z-10 pr-1 text-[11.5px] font-medium ${
                        isError
                          ? active
                            ? "text-white"
                            : "text-[var(--apple-red)]"
                          : active
                          ? "text-white/85"
                          : "text-[var(--ink-muted)]"
                      }`}
                    >
                      {count}
                    </span>
                  )
                )}
              </button>
            );
          })}
        </nav>

        {/* Quiet Footer Utilities */}
        <div className="mt-2 flex shrink-0 items-center justify-between gap-1 border-t border-[var(--divider)] pt-2.5">
          <div className="flex items-center gap-0.5">
            <button
              type="button"
              onClick={onRescan}
              disabled={rescanning}
              className="apple-btn apple-btn-ghost h-7 px-2 text-[12px]"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${rescanning ? "animate-spin" : ""}`}
                strokeWidth={1.8}
              />
              <span>{rescanning ? "扫描" : "刷新"}</span>
            </button>

            {appPaths && (
              <button
                type="button"
                onClick={onOpenUserPlugins}
                title={appPaths.user_plugins_dir}
                className="apple-btn apple-btn-ghost h-7 px-2 text-[12px]"
              >
                <FolderOpen className="h-3.5 w-3.5" strokeWidth={1.8} />
                <span>目录</span>
              </button>
            )}
          </div>

          <button
            type="button"
            onClick={onOpenUpdates}
            title={hasAvailableUpdate ? "发现新版本，点击查看更新" : "软件更新与源配置"}
            className="apple-btn apple-btn-ghost relative h-7 px-2 font-mono text-[11px] text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
          >
            <span>v{appVersion}</span>
            {hasAvailableUpdate && (
              <span className="h-1.5 w-1.5 rounded-full bg-[var(--apple-blue)]" />
            )}
          </button>
        </div>
      </aside>
    </div>
  );
}
