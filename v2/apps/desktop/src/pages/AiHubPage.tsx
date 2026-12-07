import { Sparkles } from "lucide-react";
import { lazy, Suspense } from "react";
import type {
  AppLaunchProfile,
  DiscoveredApp,
  LaunchPlan,
  LaunchReceipt,
  LinkedToolStatus,
} from "../features/timezone/profiles";

const TimezoneLauncherView = lazy(() =>
  import("../features/timezone/TimezoneLauncherView").then((m) => ({
    default: m.TimezoneLauncherView,
  }))
);

interface AiHubPageProps {
  platform?: string;
  profiles: AppLaunchProfile[];
  savedProfileIds: Set<string>;
  focusedProfileId?: string;
  discoveredApps: DiscoveredApp[];
  linkedTools: LinkedToolStatus[];
  loadingDiscovery: boolean;
  onChangeProfiles: (profiles: AppLaunchProfile[]) => void;
  onSaveProfile: (profile: AppLaunchProfile) => Promise<void>;
  onDeleteProfile: (profileId: string) => Promise<void>;
  onPreflightProfile: (profile: AppLaunchProfile) => Promise<LaunchPlan>;
  onLaunchProfile: (
    profile: AppLaunchProfile,
    approveHookFingerprint?: string | null
  ) => Promise<LaunchReceipt>;
  onRefreshDiscovery: () => void;
  onBrowseApp: (profileId: string) => void;
  onBrowseHook: (profileId: string) => void;
  onBrowseIsolatedDir: (profileId: string) => void;
  onDetectPublicIp: () => Promise<{
    ip: string;
    suggestedTimezone: string;
    countryOrCity?: string;
  }>;
  onOpenAssistant: () => void;
}

export function AiHubPage({
  platform,
  profiles,
  savedProfileIds,
  focusedProfileId,
  discoveredApps,
  linkedTools,
  loadingDiscovery,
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
  onOpenAssistant,
}: AiHubPageProps) {
  const isWindows = platform === "windows";
  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-[14px] font-semibold text-[var(--ink-primary)]">
            {isWindows ? "环境启动（时区隔离）" : "环境启动（时区隔离与关联工具）"}
          </h2>
          <p className="mt-0.5 text-[12px] text-[var(--ink-secondary)]">
            按单次进程注入独立 IANA 时区，不改动系统全局时钟
          </p>
        </div>
        <button
          type="button"
          onClick={onOpenAssistant}
          className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
        >
          <Sparkles className="h-3.5 w-3.5 text-[var(--apple-blue)]" strokeWidth={1.9} />
          <span>{isWindows ? "唤起全局助手 (Ctrl+J)" : "唤起全局助手 (⌘J)"}</span>
        </button>
      </div>

      <Suspense
        fallback={
          <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
            正在载入环境启动器…
          </div>
        }
      >
        <TimezoneLauncherView
          platform={platform}
          profiles={profiles}
          savedProfileIds={savedProfileIds}
          initialSelectedId={focusedProfileId}
          discoveredApps={discoveredApps}
          linkedTools={linkedTools}
          loadingDiscovery={loadingDiscovery}
          onChangeProfiles={onChangeProfiles}
          onSaveProfile={onSaveProfile}
          onDeleteProfile={onDeleteProfile}
          onPreflightProfile={onPreflightProfile}
          onLaunchProfile={onLaunchProfile}
          onRefreshDiscovery={onRefreshDiscovery}
          onBrowseApp={onBrowseApp}
          onBrowseHook={onBrowseHook}
          onBrowseIsolatedDir={onBrowseIsolatedDir}
          onDetectPublicIp={onDetectPublicIp}
        />
      </Suspense>
    </div>
  );
}
