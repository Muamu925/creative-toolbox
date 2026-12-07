import {
  AlertTriangle,
  Blocks,
  Clock,
  Download,
  ExternalLink,
  FolderInput,
  FolderOpen,
  Layers,
  PenTool,
  RefreshCw,
  ScanSearch,
  ShieldCheck,
  Type,
} from "lucide-react";
import { useMemo, useState } from "react";
import { AppleIconBadge, type AppleBadgeTone } from "../components/AppleIconBadge";
import { PluginCard } from "../components/PluginCard";
import {
  importLocalPlugin,
  installMarketplacePlugin,
  openExternalUrl,
  pickSinglePathDialog,
  setPluginEnabled,
} from "../lib/tauri";
import type {
  AppPathsInfo,
  MarketplaceIndex,
  PluginRegistry,
} from "../types/plugin";

interface MarketplacePageProps {
  registry: PluginRegistry;
  marketplace: MarketplaceIndex;
  appPaths: AppPathsInfo | null;
  onRegistryUpdated: (registry: PluginRegistry) => void;
  onRescan: () => void;
  onOpenPlugin: (pluginId: string) => void;
  onOpenUserPlugins: () => void;
  onNotify: (message: string) => void;
}

const STATUS_LABEL: Record<string, { label: string; tone: string }> = {
  installed: { label: "已内置", tone: "text-[var(--apple-green)]" },
  available: { label: "可安装", tone: "text-[var(--apple-blue-ink)]" },
  planned: { label: "规划中", tone: "text-[var(--ink-muted)]" },
};

function indexVisual(
  id: string,
  installed: boolean
): { icon: typeof Blocks; tone: AppleBadgeTone } {
  if (id.includes("vtracer")) return { icon: PenTool, tone: "orange" };
  if (id.includes("inspect")) return { icon: ScanSearch, tone: "teal" };
  if (id.includes("launcher")) return { icon: Clock, tone: "indigo" };
  if (id.includes("autosave")) return { icon: ShieldCheck, tone: "green" };
  if (id.includes("font")) return { icon: Type, tone: "blue" };
  if (id.includes("illustrator")) return { icon: Layers, tone: "orange" };
  return { icon: Blocks, tone: installed ? "green" : "gray" };
}

export function MarketplacePage({
  registry,
  marketplace,
  appPaths,
  onRegistryUpdated,
  onRescan,
  onOpenPlugin,
  onOpenUserPlugins,
  onNotify,
}: MarketplacePageProps) {
  const [installingId, setInstallingId] = useState<string | null>(null);
  const installedIds = useMemo(
    () => new Set(registry.plugins.map((p) => p.manifest.id)),
    [registry.plugins]
  );

  const handleToggle = async (pluginId: string, enabled: boolean) => {
    try {
      const updated = await setPluginEnabled(pluginId, enabled);
      onRegistryUpdated(updated);
      onNotify(enabled ? "已启用插件" : "已禁用插件");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "状态切换失败");
    }
  };

  const handleImportLocal = async () => {
    try {
      const dir = await pickSinglePathDialog(true);
      if (!dir) return;
      const [manifest, updated] = await importLocalPlugin(dir);
      onRegistryUpdated(updated);
      onNotify(`已导入 ${manifest.name}`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "导入插件失败");
    }
  };

  const handleInstallTemplate = async (pluginId: string) => {
    setInstallingId(pluginId);
    try {
      const [manifest, updated] = await installMarketplacePlugin(pluginId);
      onRegistryUpdated(updated);
      onNotify(`已安装扩展「${manifest.name}」，现可直接在工作台或插件运行页使用`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "安装扩展失败");
    } finally {
      setInstallingId(null);
    }
  };

  return (
    <div className="space-y-5">
      {/* Compact Action Strip */}
      <div className="flex flex-wrap items-center justify-end gap-2">
        <button
          type="button"
          onClick={onRescan}
          className="apple-btn apple-btn-secondary h-[30px] px-3 text-[12px]"
        >
          <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.8} />
          <span>刷新</span>
        </button>
        {appPaths && (
          <button
            type="button"
            onClick={onOpenUserPlugins}
            className="apple-btn apple-btn-secondary h-[30px] px-3 text-[12px]"
          >
            <FolderOpen className="h-3.5 w-3.5" strokeWidth={1.8} />
            <span>目录</span>
          </button>
        )}
        <button
          type="button"
          onClick={handleImportLocal}
          className="apple-btn apple-btn-primary h-[30px] px-3.5 text-[12px]"
        >
          <FolderInput className="h-3.5 w-3.5" strokeWidth={1.8} />
          <span>导入插件</span>
        </button>
      </div>

      {registry.load_errors.length > 0 && (
        <section className="rounded-[13px] border border-[var(--apple-red-border)] bg-[var(--apple-red-soft)] p-3.5">
          <h2 className="flex items-center gap-2 text-[12.5px] font-medium text-[var(--apple-red)]">
            <AlertTriangle className="h-4 w-4 shrink-0" strokeWidth={1.8} />
            <span>{registry.load_errors.length} 个插件清单校验失败</span>
          </h2>
          <ul className="mt-2 space-y-1 font-mono text-[11px] text-[var(--apple-red)]">
            {registry.load_errors.map((err) => (
              <li key={err.dir}>
                {err.dir} — {err.reason}
              </li>
            ))}
          </ul>
        </section>
      )}

      {/* Group 1: Local Plugins */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          本地插件
        </h2>
        <div className="apple-group">
          {registry.plugins.length === 0 ? (
            <div className="apple-row justify-center py-8 text-[13px] text-[var(--ink-muted)]">
              未发现本地插件
            </div>
          ) : (
            registry.plugins.map((record) => (
              <PluginCard
                key={record.manifest.id}
                record={record}
                onOpen={onOpenPlugin}
                onToggleEnabled={handleToggle}
              />
            ))
          )}
        </div>
      </section>

      {/* Group 2: Extension Index */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            扩展索引
          </h2>
          {marketplace.updated_at && (
            <span className="tabular-nums font-mono text-[11px] text-[var(--ink-muted)]">
              {marketplace.updated_at}
            </span>
          )}
        </div>

        <div className="apple-group">
          {marketplace.plugins.map((item) => {
            const isLocalInstalled = installedIds.has(item.id);
            const effectiveStatus = isLocalInstalled ? "installed" : item.status;
            const st = STATUS_LABEL[effectiveStatus] ?? {
              label: effectiveStatus,
              tone: "text-[var(--ink-muted)]",
            };
            const visual = indexVisual(item.id, effectiveStatus === "installed");
            const canOneClickInstall =
              !isLocalInstalled && Boolean(item.template_id);
            return (
              <div key={item.id} className="apple-row apple-row-interactive">
                <div className="flex min-w-0 flex-1 items-center gap-3">
                  <AppleIconBadge
                    icon={visual.icon}
                    tone={effectiveStatus === "planned" ? "gray" : visual.tone}
                    size="md"
                  />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[13.5px] font-medium text-[var(--ink-primary)]">
                      {item.name}
                    </p>
                    <p className="mt-0.5 truncate text-[12px] text-[var(--ink-secondary)]">
                      {item.description}
                    </p>
                  </div>
                </div>

                <div className="flex shrink-0 items-center gap-2.5">
                  {canOneClickInstall ? (
                    <button
                      type="button"
                      disabled={installingId === item.id}
                      onClick={() => void handleInstallTemplate(item.id)}
                      className="apple-btn apple-btn-primary h-7 px-3 text-[11.5px]"
                    >
                      <Download className="h-3.5 w-3.5" strokeWidth={1.9} />
                      <span>{installingId === item.id ? "安装中..." : "一键安装"}</span>
                    </button>
                  ) : isLocalInstalled ? (
                    <button
                      type="button"
                      onClick={() => onOpenPlugin(item.id)}
                      className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                    >
                      打开
                    </button>
                  ) : (
                    <span className={`text-[12px] font-medium ${st.tone}`}>
                      {st.label}
                    </span>
                  )}
                  {item.repo_url && (
                    <button
                      type="button"
                      title="源码仓库"
                      aria-label={`打开 ${item.name} 仓库`}
                      onClick={() => openExternalUrl(item.repo_url!)}
                      className="apple-btn apple-btn-ghost h-7 w-7 p-0 text-[var(--ink-muted)]"
                    >
                      <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.8} />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
