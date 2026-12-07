import { lazy, Suspense } from "react";
import { SegmentedTabs } from "../components/SegmentedTabs";
import type { UpdateCheckReport, UpdaterStateView } from "../lib/updater";
import type {
  AppPathsInfo,
  ExtensionsSubTab,
  MarketplaceIndex,
  PluginRegistry,
  RuntimeView,
} from "../types/plugin";

const MarketplacePage = lazy(() =>
  import("./MarketplacePage").then((m) => ({ default: m.MarketplacePage }))
);
const RuntimesPage = lazy(() =>
  import("./RuntimesPage").then((m) => ({ default: m.RuntimesPage }))
);
const SoftwareUpdateView = lazy(() =>
  import("../features/updater/SoftwareUpdateView").then((m) => ({
    default: m.SoftwareUpdateView,
  }))
);

interface ExtensionsHubPageProps {
  subTab: ExtensionsSubTab;
  onChangeSubTab: (next: ExtensionsSubTab) => void;
  registry: PluginRegistry;
  marketplace: MarketplaceIndex;
  runtimes: RuntimeView[];
  appPaths: AppPathsInfo | null;
  onRegistryUpdated: (registry: PluginRegistry) => void;
  onRuntimesUpdated: (runtimes: RuntimeView[]) => void;
  onRescan: () => void;
  onOpenPlugin: (pluginId: string) => void;
  onOpenUserPlugins: () => void;
  updaterState: UpdaterStateView | null;
  updateReport: UpdateCheckReport | null;
  checkingUpdate: boolean;
  onCheckUpdateNow: (force?: boolean, probeAll?: boolean) => Promise<void>;
  onUpdaterStateChanged: (next: UpdaterStateView) => void;
  onNotify: (msg: string) => void;
}

export function ExtensionsHubPage({
  subTab,
  onChangeSubTab,
  registry,
  marketplace,
  runtimes,
  appPaths,
  onRegistryUpdated,
  onRuntimesUpdated,
  onRescan,
  onOpenPlugin,
  onOpenUserPlugins,
  updaterState,
  updateReport,
  checkingUpdate,
  onCheckUpdateNow,
  onUpdaterStateChanged,
  onNotify,
}: ExtensionsHubPageProps) {
  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedTabs
          id="extensions-hub-tabs"
          value={subTab}
          onChange={(v) => onChangeSubTab(v as ExtensionsSubTab)}
          options={[
            { id: "plugins", label: "插件管理" },
            { id: "runtimes", label: "引擎管理" },
            { id: "updates", label: "软件更新" },
          ]}
        />
      </div>

      <Suspense
        fallback={
          <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
            正在载入扩展与更新模块…
          </div>
        }
      >
        {subTab === "plugins" && (
          <MarketplacePage
            registry={registry}
            marketplace={marketplace}
            appPaths={appPaths}
            onRegistryUpdated={onRegistryUpdated}
            onRescan={onRescan}
            onOpenPlugin={onOpenPlugin}
            onOpenUserPlugins={onOpenUserPlugins}
            onNotify={onNotify}
          />
        )}

        {subTab === "runtimes" && (
          <RuntimesPage
            runtimes={runtimes}
            appPaths={appPaths}
            onRuntimesUpdated={onRuntimesUpdated}
            onNotify={onNotify}
          />
        )}

        {subTab === "updates" && (
          <SoftwareUpdateView
            updaterState={updaterState}
            report={updateReport}
            checking={checkingUpdate}
            onCheckNow={onCheckUpdateNow}
            onUpdaterStateChanged={onUpdaterStateChanged}
            onNotify={onNotify}
          />
        )}
      </Suspense>
    </div>
  );
}
