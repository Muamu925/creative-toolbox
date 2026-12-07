import {
  Blocks,
  Box,
  Clock,
  Cpu,
  FolderOpen,
  LayoutGrid,
  MessageSquare,
  Moon,
  PenTool,
  Play,
  RefreshCw,
  ScanText,
  Search,
  ShieldCheck,
  Sparkles,
  Sun,
  Type,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { AppLaunchProfile } from "../features/timezone/profiles";
import type { ResolvedTheme, ThemeMode } from "../lib/theme";
import type {
  ExternalToolView,
  NavLocation,
  PluginRecord,
} from "../types/plugin";
import { AppleIconBadge, type AppleBadgeTone } from "./AppleIconBadge";

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  plugins: PluginRecord[];
  launchProfiles: AppLaunchProfile[];
  externalTools: ExternalToolView[];
  resolvedTheme: ResolvedTheme;
  hasAppPaths: boolean;
  onNavigate: (loc: NavLocation) => void;
  onOpenPlugin: (pluginId: string) => void;
  onSelectProfile: (profileId: string) => void;
  onLaunchExternalTool: (toolId: string, name: string) => void;
  onRescan: () => void;
  onOpenUserPlugins: () => void;
  onChangeThemeMode: (mode: ThemeMode) => void;
}

interface PaletteItem {
  id: string;
  group: string;
  title: string;
  meta?: string;
  keywords: string;
  shortcut?: string;
  icon: typeof LayoutGrid;
  tone: AppleBadgeTone;
  onSelect: () => void;
}

export function CommandPalette({
  open,
  onClose,
  plugins,
  launchProfiles,
  externalTools,
  resolvedTheme,
  hasAppPaths,
  onNavigate,
  onOpenPlugin,
  onSelectProfile,
  onLaunchExternalTool,
  onRescan,
  onOpenUserPlugins,
  onChangeThemeMode,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIndex(0);
      window.requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);

  const items = useMemo<PaletteItem[]>(() => {
    const list: PaletteItem[] = [
      {
        id: "nav-workbench",
        group: "导航",
        title: "工作台",
        meta: "仪表盘 · 休息提醒",
        keywords: "workbench 工作台 仪表盘 电量 储存 休息 屏幕时间",
        shortcut: "⌘1",
        icon: LayoutGrid,
        tone: "blue",
        onSelect: () => onNavigate({ tab: "workbench" }),
      },
      {
        id: "nav-design-autosave",
        group: "设计辅助",
        title: "自动保存核验",
        meta: "设计辅助",
        keywords: "autosave 自动保存 备份 核验",
        shortcut: "⌘2",
        icon: ShieldCheck,
        tone: "green",
        onSelect: () => onNavigate({ tab: "design", designSub: "autosave" }),
      },
      {
        id: "nav-design-fonts",
        group: "设计辅助",
        title: "字体管理",
        meta: "设计辅助",
        keywords: "fonts 字体 商用 激活 对照",
        icon: Type,
        tone: "pink",
        onSelect: () => onNavigate({ tab: "design", designSub: "fonts" }),
      },
      {
        id: "nav-design-recovery",
        group: "设计辅助",
        title: "转曲还原（Illustrator）",
        meta: "设计辅助",
        keywords: "illustrator aip 转曲 还原 文字 轮廓",
        icon: ScanText,
        tone: "indigo",
        onSelect: () => onNavigate({ tab: "design", designSub: "recovery" }),
      },
      {
        id: "nav-design-toolkit",
        group: "设计辅助",
        title: "效率百宝箱",
        meta: "剪贴板 · 暂存架 · 取色 · OCR",
        keywords: "toolkit 百宝箱 剪贴板 净化链接 片段 暂存架 取色器 cmyk ocr 二维码",
        icon: Sparkles,
        tone: "orange",
        onSelect: () => onNavigate({ tab: "design", designSub: "toolkit" }),
      },
      {
        id: "nav-ai-launcher",
        group: "AI 效率",
        title: "环境与时区启动",
        meta: "AI 效率",
        keywords: "timezone launcher 时区 启动 代理 codex",
        shortcut: "⌘3",
        icon: Clock,
        tone: "indigo",
        onSelect: () => onNavigate({ tab: "ai", aiSub: "launcher" }),
      },
      {
        id: "nav-ai-assistant",
        group: "AI 效率",
        title: "智能助手（BYOK DeepSeek）",
        meta: "AI 效率",
        keywords: "ai deepseek assistant 助手 问答 文档",
        icon: MessageSquare,
        tone: "purple",
        onSelect: () => onNavigate({ tab: "ai", aiSub: "assistant" }),
      },
      {
        id: "nav-runner",
        group: "导航",
        title: "插件运行",
        keywords: "runner plugin 插件 运行",
        shortcut: "⌘4",
        icon: Play,
        tone: "orange",
        onSelect: () => onNavigate({ tab: "runner" }),
      },
      {
        id: "nav-external",
        group: "导航",
        title: "外部工具",
        keywords: "external tools 外部 工具",
        shortcut: "⌘5",
        icon: Box,
        tone: "teal",
        onSelect: () => onNavigate({ tab: "external" }),
      },
      {
        id: "nav-ext-plugins",
        group: "扩展与引擎",
        title: "插件管理",
        meta: "扩展与引擎",
        keywords: "plugins 插件 管理 导入",
        shortcut: "⌘6",
        icon: Blocks,
        tone: "green",
        onSelect: () => onNavigate({ tab: "extensions", extensionsSub: "plugins" }),
      },
      {
        id: "nav-ext-runtimes",
        group: "扩展与引擎",
        title: "引擎管理",
        meta: "扩展与引擎",
        keywords: "runtimes engine 引擎 ffmpeg",
        icon: Cpu,
        tone: "graphite",
        onSelect: () =>
          onNavigate({ tab: "extensions", extensionsSub: "runtimes" }),
      },
      {
        id: "nav-ext-updates",
        group: "扩展与引擎",
        title: "软件更新",
        meta: "GitHub 优先 · 宝塔备用",
        keywords: "update upgrade 更新 升级 版本 github 宝塔",
        icon: RefreshCw,
        tone: "blue",
        onSelect: () =>
          onNavigate({ tab: "extensions", extensionsSub: "updates" }),
      },
      {
        id: "nav-design-root",
        group: "导航",
        title: "设计辅助",
        keywords: "design 设计 辅助",
        icon: PenTool,
        tone: "pink",
        onSelect: () => onNavigate({ tab: "design" }),
      },
      {
        id: "nav-ai-root",
        group: "导航",
        title: "AI 效率",
        keywords: "ai 效率",
        icon: Sparkles,
        tone: "indigo",
        onSelect: () => onNavigate({ tab: "ai" }),
      },
    ];

    for (const record of plugins) {
      const m = record.manifest;
      list.push({
        id: `plugin-${m.id}`,
        group: "插件",
        title: m.name,
        meta:
          m.accepted_extensions.length > 0
            ? m.accepted_extensions.join(" · ")
            : undefined,
        keywords: `${m.id} ${m.name} ${m.category} ${m.tags.join(" ")} ${m.accepted_extensions.join(" ")}`,
        icon: Play,
        tone: "orange",
        onSelect: () => onOpenPlugin(m.id),
      });
    }

    for (const profile of launchProfiles) {
      list.push({
        id: `profile-${profile.id}`,
        group: "环境启动配置",
        title: profile.name,
        meta: profile.timezone,
        keywords: `${profile.name} ${profile.timezone} ${profile.appPath}`,
        icon: Clock,
        tone: "indigo",
        onSelect: () => onSelectProfile(profile.id),
      });
    }

    for (const item of externalTools) {
      if (!item.detected) continue;
      list.push({
        id: `ext-${item.entry.id}`,
        group: "外部工具",
        title: `启动 ${item.entry.name}`,
        meta: item.entry.category,
        keywords: `${item.entry.name} ${item.entry.id} ${item.entry.category}`,
        icon: Box,
        tone: "teal",
        onSelect: () => onLaunchExternalTool(item.entry.id, item.entry.name),
      });
    }

    list.push({
      id: "act-rescan",
      group: "操作",
      title: "刷新插件目录",
      keywords: "rescan refresh 扫描 刷新 插件",
      icon: RefreshCw,
      tone: "gray",
      onSelect: onRescan,
    });

    if (hasAppPaths) {
      list.push({
        id: "act-open-plugins",
        group: "操作",
        title: "打开插件目录",
        keywords: "folder plugins 目录",
        icon: FolderOpen,
        tone: "blue",
        onSelect: onOpenUserPlugins,
      });
    }

    list.push({
      id: "act-theme",
      group: "操作",
      title: resolvedTheme === "dark" ? "切换为浅色外观" : "切换为深色外观",
      keywords: "theme dark light 主题 浅色 深色 外观",
      icon: resolvedTheme === "dark" ? Sun : Moon,
      tone: "graphite",
      onSelect: () =>
        onChangeThemeMode(resolvedTheme === "dark" ? "light" : "dark"),
    });

    return list;
  }, [
    plugins,
    launchProfiles,
    externalTools,
    resolvedTheme,
    hasAppPaths,
    onNavigate,
    onOpenPlugin,
    onSelectProfile,
    onLaunchExternalTool,
    onRescan,
    onOpenUserPlugins,
    onChangeThemeMode,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (item) =>
        item.title.toLowerCase().includes(q) ||
        (item.meta?.toLowerCase().includes(q) ?? false) ||
        item.keywords.toLowerCase().includes(q) ||
        item.group.toLowerCase().includes(q)
    );
  }, [items, query]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIndex((prev) =>
          filtered.length === 0 ? 0 : (prev + 1) % filtered.length
        );
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIndex((prev) =>
          filtered.length === 0
            ? 0
            : (prev - 1 + filtered.length) % filtered.length
        );
      } else if (e.key === "Enter") {
        const chosen = filtered[activeIndex];
        if (chosen) {
          e.preventDefault();
          chosen.onSelect();
          onClose();
        }
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [open, filtered, activeIndex, onClose]);

  const grouped: {
    group: string;
    entries: { item: PaletteItem; flatIndex: number }[];
  }[] = [];
  const groupMap = new Map<string, { item: PaletteItem; flatIndex: number }[]>();
  filtered.forEach((item, flatIndex) => {
    let arr = groupMap.get(item.group);
    if (!arr) {
      arr = [];
      groupMap.set(item.group, arr);
      grouped.push({ group: item.group, entries: arr });
    }
    arr.push({ item, flatIndex });
  });

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          role="dialog"
          aria-modal="true"
          aria-label="聚焦搜索"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.14 }}
          onClick={onClose}
          className="fixed inset-0 flex items-start justify-center bg-black/18 px-4 pt-[13vh] backdrop-blur-[4px]"
          style={{ zIndex: "var(--z-palette)" }}
        >
          <motion.div
            initial={{ opacity: 0, y: -8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -6, scale: 0.985 }}
            transition={{ type: "spring", stiffness: 460, damping: 34 }}
            onClick={(e) => e.stopPropagation()}
            className="apple-glass-sidebar w-full max-w-[520px] overflow-hidden !rounded-[20px]"
            style={{ boxShadow: "var(--shadow-floating)" }}
          >
            <div className="flex items-center gap-3 border-b border-[var(--divider)] px-4 py-3.5">
              <Search
                className="h-[18px] w-[18px] shrink-0 text-[var(--ink-muted)]"
                strokeWidth={2}
              />
              <input
                ref={inputRef}
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="聚焦搜索"
                className="w-full bg-transparent text-[15px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none"
              />
              <span className="apple-kbd shrink-0">Esc</span>
            </div>

            <div className="max-h-[340px] overflow-y-auto p-2">
              {grouped.length === 0 ? (
                <div className="py-10 text-center text-[13px] text-[var(--ink-muted)]">
                  无匹配项
                </div>
              ) : (
                grouped.map((section) => (
                  <div key={section.group} className="mb-2 last:mb-0">
                    <p className="px-2.5 py-1 text-[11px] font-medium text-[var(--ink-muted)]">
                      {section.group}
                    </p>
                    {section.entries.map(({ item, flatIndex }) => {
                      const active = flatIndex === activeIndex;
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onMouseEnter={() => setActiveIndex(flatIndex)}
                          onClick={() => {
                            item.onSelect();
                            onClose();
                          }}
                          className={`flex h-[36px] w-full items-center justify-between gap-3 rounded-[10px] px-2.5 text-left transition-colors ${
                            active
                              ? "bg-[var(--apple-blue)] text-white"
                              : "text-[var(--ink-primary)] hover:bg-[var(--bg-row-hover)]"
                          }`}
                        >
                          <span className="flex min-w-0 items-center gap-2.5">
                            <AppleIconBadge
                              icon={item.icon}
                              tone={item.tone}
                              size="sm"
                            />
                            <span className="truncate text-[13px] font-medium">
                              {item.title}
                            </span>
                            {item.meta && (
                              <span
                                className={`truncate font-mono text-[11px] ${
                                  active
                                    ? "text-white/75"
                                    : "text-[var(--ink-muted)]"
                                }`}
                              >
                                {item.meta}
                              </span>
                            )}
                          </span>
                          {item.shortcut && (
                            <span
                              className={`shrink-0 font-mono text-[11px] ${
                                active
                                  ? "text-white/85"
                                  : "text-[var(--ink-muted)]"
                              }`}
                            >
                              {item.shortcut}
                            </span>
                          )}
                        </button>
                      );
                    })}
                  </div>
                ))
              )}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
