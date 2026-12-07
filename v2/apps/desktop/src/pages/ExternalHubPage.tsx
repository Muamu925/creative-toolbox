import {
  Box,
  ExternalLink,
  Film,
  FolderCog,
  Image as ImageIcon,
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  Terminal,
} from "lucide-react";
import { useMemo, useState } from "react";
import { AppleIconBadge, type AppleBadgeTone } from "../components/AppleIconBadge";
import { SegmentedTabs } from "../components/SegmentedTabs";
import {
  launchExternalTool,
  listExternalTools,
  openExternalUrl,
  pickSinglePathDialog,
  setExternalToolPath,
} from "../lib/tauri";
import type { ExternalToolView } from "../types/plugin";

interface ExternalHubPageProps {
  tools: ExternalToolView[];
  onToolsUpdated: (tools: ExternalToolView[]) => void;
  onNotify: (message: string) => void;
}

function categoryVisual(category: string): {
  icon: typeof Box;
  tone: AppleBadgeTone;
} {
  if (category.includes("AI")) return { icon: Terminal, tone: "indigo" };
  if (category.includes("图像")) return { icon: ImageIcon, tone: "blue" };
  if (category.includes("音视频")) return { icon: Film, tone: "orange" };
  return { icon: Box, tone: "teal" };
}

export function ExternalHubPage({
  tools,
  onToolsUpdated,
  onNotify,
}: ExternalHubPageProps) {
  const [category, setCategory] = useState<string>("全部");
  const [query, setQuery] = useState("");
  const [refreshing, setRefreshing] = useState(false);

  const categoryOptions = useMemo(() => {
    const set = new Set<string>();
    for (const item of tools) set.add(item.entry.category);
    return ["全部", ...Array.from(set)].map((c) => ({ id: c, label: c }));
  }, [tools]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return tools.filter((t) => {
      if (category !== "全部" && t.entry.category !== category) return false;
      if (!q) return true;
      return (
        t.entry.name.toLowerCase().includes(q) ||
        t.entry.summary.toLowerCase().includes(q) ||
        t.entry.category.toLowerCase().includes(q)
      );
    });
  }, [tools, category, query]);

  const readyTools = useMemo(
    () => filtered.filter((t) => Boolean(t.detected)),
    [filtered]
  );
  const pendingTools = useMemo(
    () => filtered.filter((t) => !t.detected),
    [filtered]
  );

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      const updated = await listExternalTools(true);
      onToolsUpdated(updated);
      onNotify("已完成工具探测");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : String(err));
    } finally {
      setRefreshing(false);
    }
  };

  const handleLaunch = async (toolId: string, name: string) => {
    try {
      await launchExternalTool(toolId);
      onNotify(`已启动 ${name}`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "启动失败");
    }
  };

  const handleBindPath = async (toolId: string, name: string) => {
    try {
      const selected = await pickSinglePathDialog(false);
      if (!selected) return;
      const updated = await setExternalToolPath(toolId, selected);
      onToolsUpdated(updated);
      onNotify(`已绑定 ${name}`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "绑定路径失败");
    }
  };

  const handleClearCustom = async (toolId: string, name: string) => {
    try {
      const updated = await setExternalToolPath(toolId, null);
      onToolsUpdated(updated);
      onNotify(`已重置 ${name} 路径`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "重置失败");
    }
  };

  const renderToolRow = ({ entry, detected, custom_path }: ExternalToolView) => {
    const visual = categoryVisual(entry.category);
    return (
      <div key={entry.id} className="apple-row apple-row-interactive">
        <div className="flex min-w-0 flex-1 items-center gap-3">
          <AppleIconBadge icon={visual.icon} tone={visual.tone} size="md" />

          <div className="min-w-0 flex-1" title={detected?.path}>
            <p className="truncate text-[13.5px] font-medium text-[var(--ink-primary)]">
              {entry.name}
            </p>
            <p className="mt-0.5 truncate text-[12px] text-[var(--ink-secondary)]">
              {entry.summary}
            </p>
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          {detected ? (
            <>
              <button
                type="button"
                onClick={() => handleLaunch(entry.id, entry.name)}
                className="apple-btn apple-btn-primary h-[28px] px-3.5 text-[12px]"
              >
                <Play className="h-3 w-3 fill-current" />
                <span>启动</span>
              </button>
              <button
                type="button"
                title="绑定路径"
                aria-label={`绑定 ${entry.name} 路径`}
                onClick={() => handleBindPath(entry.id, entry.name)}
                className="apple-btn apple-btn-ghost h-7 w-7 p-0"
              >
                <FolderCog className="h-3.5 w-3.5" strokeWidth={1.8} />
              </button>
              {custom_path && (
                <button
                  type="button"
                  title="重置路径"
                  aria-label={`重置 ${entry.name} 路径`}
                  onClick={() => handleClearCustom(entry.id, entry.name)}
                  className="apple-btn apple-btn-ghost h-7 w-7 p-0"
                >
                  <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.8} />
                </button>
              )}
            </>
          ) : (
            <button
              type="button"
              onClick={() => handleBindPath(entry.id, entry.name)}
              className="apple-btn apple-btn-secondary h-[28px] px-3 text-[12px]"
            >
              绑定路径
            </button>
          )}

          <button
            type="button"
            title="发布页"
            aria-label={`打开 ${entry.name} 发布页`}
            onClick={() => openExternalUrl(entry.releases_url)}
            className="apple-btn apple-btn-ghost h-7 w-7 p-0 text-[var(--ink-muted)]"
          >
            <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.8} />
          </button>
        </div>
      </div>
    );
  };

  return (
    <div className="space-y-5">
      {/* Compact Toolbar Row */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedTabs
          id="apple-external-cat"
          options={categoryOptions}
          value={category}
          onChange={setCategory}
        />

        <div className="flex items-center gap-2">
          <div className="apple-search-pill relative flex h-[30px] w-[180px] items-center px-3">
            <Search
              className="mr-1.5 h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]"
              strokeWidth={1.9}
            />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="筛选"
              className="w-full bg-transparent text-[12.5px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none"
            />
          </div>

          <button
            type="button"
            disabled={refreshing}
            onClick={() => void handleRefresh()}
            className="apple-btn apple-btn-secondary h-[30px] px-3 text-[12px]"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`}
              strokeWidth={1.8}
            />
            <span>{refreshing ? "探测中…" : "探测"}</span>
          </button>
        </div>
      </div>

      {filtered.length === 0 ? (
        <div className="apple-group">
          <div className="apple-row justify-center py-10 text-[13px] text-[var(--ink-muted)]">
            无匹配工具
          </div>
        </div>
      ) : (
        <div className="space-y-5">
          {readyTools.length > 0 && (
            <section className="space-y-2">
              <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
                已就绪
              </h2>
              <div className="apple-group">
                {readyTools.map(renderToolRow)}
              </div>
            </section>
          )}

          {pendingTools.length > 0 && (
            <section className="space-y-2">
              <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
                可配置
              </h2>
              <div className="apple-group">
                {pendingTools.map(renderToolRow)}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
