import {
  ChevronRight,
  Clock,
  Code2,
  Layers,
  PenTool,
  ScanSearch,
  Sparkles,
} from "lucide-react";
import type { PluginKind, PluginRecord } from "../types/plugin";
import { AppleIconBadge, type AppleBadgeTone } from "./AppleIconBadge";
import { AppleSwitch } from "./AppleSwitch";

function resolvePluginVisual(
  id: string,
  kind: PluginKind
): { icon: typeof Sparkles; tone: AppleBadgeTone } {
  if (id.includes("vtracer")) return { icon: PenTool, tone: "orange" };
  if (id.includes("inspect")) return { icon: ScanSearch, tone: "teal" };
  if (kind === "app-launcher") return { icon: Clock, tone: "indigo" };
  if (kind === "host-script") return { icon: Code2, tone: "green" };
  if (kind === "web-panel") return { icon: Layers, tone: "blue" };
  return { icon: Sparkles, tone: "blue" };
}

interface PluginCardProps {
  record: PluginRecord;
  highlighted?: boolean;
  onOpen: (pluginId: string) => void;
  onToggleEnabled?: (pluginId: string, enabled: boolean) => void;
}

export function PluginCard({
  record,
  highlighted,
  onOpen,
  onToggleEnabled,
}: PluginCardProps) {
  const { manifest, enabled } = record;
  const visual = resolvePluginVisual(manifest.id, manifest.kind);

  return (
    <div
      className={`apple-row apple-row-interactive ${
        highlighted ? "bg-[var(--apple-blue-soft)]" : ""
      }`}
    >
      <button
        type="button"
        onClick={() => onOpen(manifest.id)}
        className="flex min-w-0 flex-1 items-center gap-3 text-left outline-none"
      >
        <AppleIconBadge icon={visual.icon} tone={visual.tone} size="md" />

        <div className="min-w-0 flex-1">
          <p className="truncate text-[13.5px] font-medium text-[var(--ink-primary)]">
            {manifest.name}
          </p>
          <p className="mt-0.5 truncate text-[12px] text-[var(--ink-secondary)]">
            {manifest.description}
          </p>
        </div>
      </button>

      <div className="flex shrink-0 items-center gap-3">
        {onToggleEnabled ? (
          <AppleSwitch
            checked={enabled}
            ariaLabel={`启用 ${manifest.name}`}
            onChange={(next) => onToggleEnabled(manifest.id, next)}
          />
        ) : (
          <button
            type="button"
            onClick={() => onOpen(manifest.id)}
            aria-label={`打开 ${manifest.name}`}
            className={`inline-flex items-center gap-1 ${
              highlighted
                ? "apple-btn apple-btn-primary h-7 px-3 text-[12px]"
                : "text-[var(--ink-muted)] transition-colors hover:text-[var(--ink-primary)]"
            }`}
          >
            {highlighted ? (
              <span>运行</span>
            ) : (
              <ChevronRight className="h-4 w-4" strokeWidth={2} />
            )}
          </button>
        )}
      </div>
    </div>
  );
}
