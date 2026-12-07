import {
  Check,
  Copy,
  Cpu,
  ExternalLink,
  FolderCog,
  FolderOpen,
  RotateCcw,
} from "lucide-react";
import { useState } from "react";
import { AppleIconBadge } from "../components/AppleIconBadge";
import {
  openExternalUrl,
  openPathInOs,
  pickSinglePathDialog,
  setRuntimePath,
} from "../lib/tauri";
import type { AppPathsInfo, RuntimeView } from "../types/plugin";

interface RuntimesPageProps {
  runtimes: RuntimeView[];
  appPaths: AppPathsInfo | null;
  onRuntimesUpdated: (runtimes: RuntimeView[]) => void;
  onNotify: (message: string) => void;
}

const SOURCE_LABELS: Record<string, string> = {
  builtin: "内置",
  custom: "自定义",
  managed: "托管",
  path: "PATH",
};

export function RuntimesPage({
  runtimes,
  appPaths,
  onRuntimesUpdated,
  onNotify,
}: RuntimesPageProps) {
  const [copiedField, setCopiedField] = useState<string | null>(null);

  const handleCopy = async (key: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedField(key);
      onNotify("已复制路径");
      window.setTimeout(() => {
        setCopiedField((prev) => (prev === key ? null : prev));
      }, 1500);
    } catch {
      onNotify("复制失败");
    }
  };

  const handleBind = async (runtimeId: string, name: string) => {
    try {
      const path = await pickSinglePathDialog(false);
      if (!path) return;
      const updated = await setRuntimePath(runtimeId, path);
      onRuntimesUpdated(updated);
      onNotify(`已绑定 ${name}`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "绑定失败");
    }
  };

  const handleClear = async (runtimeId: string, name: string) => {
    try {
      const updated = await setRuntimePath(runtimeId, null);
      onRuntimesUpdated(updated);
      onNotify(`已重置 ${name}`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "重置失败");
    }
  };

  return (
    <div className="space-y-5">
      {/* Group 1: Storage Directories */}
      {appPaths && (
        <section className="space-y-2">
          <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
            目录
          </h2>
          <div className="apple-group">
            {[
              { key: "data", label: "数据目录", value: appPaths.data_dir },
              { key: "runtimes", label: "引擎目录", value: appPaths.runtimes_dir },
            ].map((item) => (
              <div key={item.key} className="apple-row">
                <div className="min-w-0 flex-1">
                  <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                    {item.label}
                  </span>
                  <p
                    title={item.value}
                    className="mt-0.5 truncate font-mono text-[11.5px] text-[var(--ink-muted)]"
                  >
                    {item.value}
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <button
                    type="button"
                    title="复制路径"
                    onClick={() => void handleCopy(item.key, item.value)}
                    className="apple-btn apple-btn-ghost h-7 w-7 p-0"
                  >
                    {copiedField === item.key ? (
                      <Check
                        className="h-3.5 w-3.5 text-[var(--apple-green)]"
                        strokeWidth={2.2}
                      />
                    ) : (
                      <Copy className="h-3.5 w-3.5" strokeWidth={1.8} />
                    )}
                  </button>
                  <button
                    type="button"
                    title="打开目录"
                    onClick={() => openPathInOs(item.value)}
                    className="apple-btn apple-btn-ghost h-7 w-7 p-0"
                  >
                    <FolderOpen className="h-3.5 w-3.5" strokeWidth={1.8} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Group 2: Runtime Engines */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          运行引擎
        </h2>
        <div className="apple-group">
          {runtimes.map(({ spec, detected, custom_path }) => (
            <div key={spec.id} className="apple-row apple-row-interactive">
              <div className="flex min-w-0 flex-1 items-center gap-3">
                <AppleIconBadge
                  icon={Cpu}
                  tone={detected ? "green" : "graphite"}
                  size="md"
                />

                <div className="min-w-0 flex-1" title={detected?.path}>
                  <p className="truncate text-[13.5px] font-medium text-[var(--ink-primary)]">
                    {spec.name}
                  </p>
                  <p className="mt-0.5 truncate text-[12px] text-[var(--ink-secondary)]">
                    {spec.description}
                  </p>
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-2">
                <span
                  className={`text-[12px] font-medium ${
                    detected
                      ? "text-[var(--apple-green)]"
                      : "text-[var(--ink-muted)]"
                  }`}
                >
                  {detected
                    ? SOURCE_LABELS[detected.source] ?? "已就绪"
                    : "未安装"}
                </span>

                {spec.kind !== "builtin" && (
                  <>
                    <button
                      type="button"
                      onClick={() => handleBind(spec.id, spec.name)}
                      className="apple-btn apple-btn-secondary h-7 px-2.5 text-[12px]"
                    >
                      <FolderCog className="h-3.5 w-3.5" strokeWidth={1.8} />
                      <span>绑定</span>
                    </button>
                    {custom_path && (
                      <button
                        type="button"
                        title="重置路径"
                        onClick={() => handleClear(spec.id, spec.name)}
                        className="apple-btn apple-btn-ghost h-7 w-7 p-0"
                      >
                        <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.8} />
                      </button>
                    )}
                  </>
                )}

                <button
                  type="button"
                  title="项目主页"
                  aria-label={`打开 ${spec.name} 主页`}
                  onClick={() => openExternalUrl(spec.homepage)}
                  className="apple-btn apple-btn-ghost h-7 w-7 p-0 text-[var(--ink-muted)]"
                >
                  <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.8} />
                </button>
              </div>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
