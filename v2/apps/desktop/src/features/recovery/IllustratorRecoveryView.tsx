import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  Download,
  Layers,
  Puzzle,
  RefreshCw,
  ScanText,
  Sparkles,
  Type,
  Undo2,
  Zap,
} from "lucide-react";
import { useEffect, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import {
  detectIllustratorHosts,
  installAipPlugin,
  type AipBridgeStatus,
  type IllustratorHostInfo,
} from "../../lib/fonts";

interface IllustratorRecoveryViewProps {
  status: AipBridgeStatus | null;
  syncing: boolean;
  onSyncGlyphIndex: () => void;
  onRefreshBridge: () => void;
  onActivateFont: (fontId: string) => void;
  onGoToFonts: () => void;
  onNotify: (msg: string) => void;
}

const BUILD_CMD =
  "python3 -B v2/native-extensions/illustrator-aip/scripts/build_and_test.py --sanitize --build-aip";

function formatUnixTimestamp(ts?: number | null): string {
  if (!ts || ts <= 0) return "";
  const d = new Date(ts * 1000);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString("zh-CN", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

export function IllustratorRecoveryView({
  status,
  syncing,
  onSyncGlyphIndex,
  onRefreshBridge,
  onActivateFont,
  onGoToFonts,
  onNotify,
}: IllustratorRecoveryViewProps) {
  const [hosts, setHosts] = useState<IllustratorHostInfo[]>([]);
  const [installingDir, setInstallingDir] = useState<string | null>(null);

  useEffect(() => {
    void detectIllustratorHosts()
      .then(setHosts)
      .catch(() => {});
  }, []);

  const handleInstallToHost = async (host: IllustratorHostInfo) => {
    setInstallingDir(host.plugins_dir);
    try {
      await installAipPlugin(host.plugins_dir);
      const refreshed = await detectIllustratorHosts().catch(() => hosts);
      setHosts(refreshed);
      onRefreshBridge();
      onNotify(`已部署最新 CTTextRecovery.aip 至 ${host.app_name}，重启 Illustrator 后生效`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "部署插件失败");
    } finally {
      setInstallingDir(null);
    }
  };

  const handleCopy = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      onNotify(`已复制${label}`);
    } catch {
      onNotify("复制失败");
    }
  };

  const startup = status?.plugin_startup ?? null;
  const lastScan = status?.last_scan ?? null;
  const pluginLoadedCleanly = startup !== null && startup.startup_err === 0;

  return (
    <div className="space-y-5">
      {/* Hero Bridge Card */}
      <section className="apple-group-padded p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <AppleIconBadge icon={ScanText} tone="indigo" size="lg" />
            <div>
              <h2 className="text-[15px] font-semibold tracking-[-0.015em] text-[var(--ink-primary)]">
                Illustrator 原生转曲还原（CTTextRecovery.aip）
              </h2>
              <p className="mt-0.5 text-[12px] text-[var(--ink-secondary)]">
                {status?.glyph_index_exists
                  ? `字形索引已就绪 · ${status.indexed_font_count} 款字体`
                  : "尚未导出共享字形索引"}
                {pluginLoadedCleanly
                  ? ` · 宿主已加载 v${startup.version}`
                  : ""}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={onSyncGlyphIndex}
              disabled={syncing}
              className="apple-btn apple-btn-primary h-8 px-3.5 text-[12.5px]"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`}
                strokeWidth={1.9}
              />
              <span>{syncing ? "同步中…" : "同步字体索引"}</span>
            </button>
            <button
              type="button"
              onClick={onRefreshBridge}
              className="apple-btn apple-btn-secondary h-8 px-3 text-[12.5px]"
            >
              刷新状态
            </button>
            <button
              type="button"
              onClick={onGoToFonts}
              className="apple-btn apple-btn-secondary h-8 px-3 text-[12.5px]"
            >
              管理字体库
            </button>
          </div>
        </div>
      </section>

      {/* Latest Illustrator Scan & Recovery Result */}
      {lastScan && (
        <section className="space-y-2">
          <div className="flex items-center justify-between px-2">
            <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
              最近一次转曲还原记录
            </h2>
            {lastScan.timestamp > 0 && (
              <span className="tabular-nums text-[11.5px] text-[var(--ink-muted)]">
                {formatUnixTimestamp(lastScan.timestamp)}
              </span>
            )}
          </div>
          <div className="apple-group">
            <div className="apple-row justify-between gap-4">
              <div className="min-w-0">
                <p className="text-[12px] text-[var(--ink-secondary)]">
                  识别文本（Vision 离线引擎）
                </p>
                <p className="mt-0.5 truncate text-[14px] font-semibold text-[var(--ink-primary)]">
                  {lastScan.ocr_ok && lastScan.recognized_text
                    ? lastScan.recognized_text
                    : "未识别出明确字符"}
                </p>
              </div>
              <div className="shrink-0 text-right tabular-nums">
                <p className="text-[12.5px] font-medium text-[var(--ink-primary)]">
                  {lastScan.estimated_font_size_pt > 0
                    ? `${lastScan.estimated_font_size_pt.toFixed(1)} pt`
                    : "—"}
                </p>
                <p className="text-[11.5px] text-[var(--ink-secondary)]">
                  {lastScan.written_back ? "已原位回写" : "仅完成备份"} ·{" "}
                  {Math.round(lastScan.ocr_confidence * 100)}%
                </p>
              </div>
            </div>

            {lastScan.candidates.slice(0, 3).map((cand, index) => (
              <div
                key={`${cand.postscript_name}-${index}`}
                className="apple-row justify-between gap-3"
              >
                <div className="flex min-w-0 items-center gap-2.5">
                  <span className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[var(--fill-secondary)] text-[11px] font-semibold tabular-nums text-[var(--ink-secondary)]">
                    {index + 1}
                  </span>
                  <div className="min-w-0">
                    <p className="truncate text-[13px] font-medium text-[var(--ink-primary)]">
                      {cand.family} {cand.style}
                    </p>
                    <p className="truncate font-mono text-[11px] text-[var(--ink-muted)]">
                      {cand.postscript_name}
                    </p>
                  </div>
                </div>

                <div className="flex shrink-0 items-center gap-2">
                  {cand.ambiguous_top2 && (
                    <span
                      title="前两名字形得分接近，建议人工对照确认"
                      className="inline-flex items-center gap-1 rounded-full bg-[var(--fill-secondary)] px-2 py-0.5 text-[11px] text-[var(--apple-orange)]"
                    >
                      <AlertTriangle className="h-3 w-3" strokeWidth={2} />
                      <span>近似</span>
                    </span>
                  )}
                  <span className="tabular-nums text-[12.5px] font-medium text-[var(--ink-secondary)]">
                    {Math.round(cand.score * 100)}%
                  </span>
                  {cand.requires_temp_activation && (
                    <button
                      type="button"
                      onClick={() => onActivateFont(cand.font_id)}
                      className="apple-btn apple-btn-primary h-7 px-2.5 text-[11.5px]"
                    >
                      <Zap className="h-3 w-3" strokeWidth={2} />
                      <span>临时激活</span>
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Bridge State Inset Group */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          本机桥接状态
        </h2>
        <div className="apple-group">
          <div className="apple-row justify-between">
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={Type} tone="blue" size="md" />
              <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                字形共享索引
              </span>
            </span>
            <span className="tabular-nums text-[12.5px] text-[var(--ink-secondary)]">
              {status?.glyph_index_exists
                ? `${status.indexed_font_count} 款已索引（${status.uninstalled_local_font_count} 款未安装本地字体）`
                : "待同步"}
            </span>
          </div>

          <div className="apple-row justify-between">
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={Sparkles} tone="teal" size="md" />
              <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                当前会话临时激活字体
              </span>
            </span>
            <span className="tabular-nums text-[12.5px] text-[var(--ink-secondary)]">
              {status?.active_temp_font_count ?? 0} 款
            </span>
          </div>

          <div className="apple-row justify-between">
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={Puzzle} tone="purple" size="md" />
              <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                Illustrator 宿主插件包
              </span>
            </span>
            <span
              className={`inline-flex items-center gap-1.5 text-[12.5px] font-medium ${
                status?.plugin_bundle_detected
                  ? "text-[var(--apple-green)]"
                  : "text-[var(--ink-muted)]"
              }`}
            >
              {status?.plugin_bundle_detected && (
                <CheckCircle2 className="h-3.5 w-3.5" strokeWidth={2} />
              )}
              <span>
                {pluginLoadedCleanly
                  ? `已挂载运行（v${startup.version} · ${formatUnixTimestamp(startup.timestamp)}）`
                  : status?.plugin_bundle_detected
                    ? "已检测到 .aip 插件"
                    : "尚未安装至宿主目录"}
              </span>
            </span>
          </div>

          <div className="apple-row justify-between">
            <span className="flex items-center gap-3">
              <AppleIconBadge icon={Layers} tone="graphite" size="md" />
              <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                Illustrator 2026 SDK
              </span>
            </span>
            <span
              className={`text-[12.5px] font-medium ${
                status?.sdk_present_in_workspace
                  ? "text-[var(--apple-green)]"
                  : "text-[var(--ink-muted)]"
              }`}
            >
              {status?.sdk_present_in_workspace ? "工作区已就绪" : "未在本地工作区检测到"}
            </span>
          </div>
        </div>
      </section>

      {/* One-Click Host Deployment */}
      {hosts.length > 0 && (
        <section className="space-y-2">
          <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
            本机 Illustrator 一键部署
          </h2>
          <div className="apple-group">
            {hosts.map((host) => {
              const busy = installingDir === host.plugins_dir;
              return (
                <div
                  key={host.plugins_dir}
                  className="apple-row justify-between gap-3"
                >
                  <div className="min-w-0">
                    <p className="truncate text-[13px] font-medium text-[var(--ink-primary)]">
                      {host.app_name}
                    </p>
                    <p
                      title={host.plugins_dir}
                      className="truncate font-mono text-[11px] text-[var(--ink-muted)]"
                    >
                      {host.plugins_dir}
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void handleInstallToHost(host)}
                    className="apple-btn apple-btn-primary h-7 shrink-0 px-3 text-[11.5px]"
                  >
                    <Download className="h-3 w-3" strokeWidth={2} />
                    <span>
                      {busy
                        ? "部署中…"
                        : host.installed
                          ? "一键更新插件"
                          : "一键安装插件"}
                    </span>
                  </button>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Core Native Engine Capabilities */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          核心引擎架构（C++17 + macOS Vision 原生）
        </h2>
        <div className="apple-group">
          <div className="apple-row justify-between gap-4">
            <span className="text-[13px] font-medium text-[var(--ink-primary)]">
              离线中英转曲识别与矢量直栅格
            </span>
            <span className="font-mono text-[11.5px] text-[var(--ink-muted)]">
              Vision OCR · VectorGlyphRasterizer
            </span>
          </div>
          <div className="apple-row justify-between gap-4">
            <span className="text-[13px] font-medium text-[var(--ink-primary)]">
              CoreText 字形比对与未安装字体预判
            </span>
            <span className="font-mono text-[11.5px] text-[var(--ink-muted)]">
              CoreText · GlyphMatchScorer v2
            </span>
          </div>
          <div className="apple-row justify-between gap-4">
            <span className="text-[13px] font-medium text-[var(--ink-primary)]">
              样式保留文本合并与原位可编辑回写
            </span>
            <span className="font-mono text-[11.5px] text-[var(--ink-muted)]">
              TextMergeEngine v2 · ATE CharFeatures
            </span>
          </div>
          <div className="apple-row justify-between gap-4">
            <span className="flex items-center gap-2 text-[13px] font-medium text-[var(--ink-primary)]">
              <Undo2 className="h-3.5 w-3.5 text-[var(--apple-blue)]" strokeWidth={1.9} />
              <span>原轮廓备份图层与单次撤销事务</span>
            </span>
            <span className="font-mono text-[11.5px] text-[var(--ink-muted)]">
              CT_Outlines_Backup · AIUndoSuite
            </span>
          </div>
        </div>
      </section>

      {/* Build & Verification Command */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          本机引擎测试与构建命令
        </h2>
        <div className="apple-group">
          <div className="apple-row justify-between gap-3">
            <code className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-[var(--ink-secondary)]">
              {BUILD_CMD}
            </code>
            <button
              type="button"
              onClick={() => void handleCopy(BUILD_CMD, "构建测试命令")}
              className="apple-btn apple-btn-secondary h-7 shrink-0 px-2.5 text-[11.5px]"
            >
              <Copy className="h-3 w-3" strokeWidth={1.9} />
              <span>复制</span>
            </button>
          </div>
          {status?.glyph_index_path && (
            <div className="apple-row justify-between gap-3">
              <code
                title={status.glyph_index_path}
                className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-[var(--ink-muted)]"
              >
                {status.glyph_index_path}
              </code>
              <button
                type="button"
                onClick={() =>
                  void handleCopy(status.glyph_index_path, "字形索引路径")
                }
                className="apple-btn apple-btn-ghost h-7 shrink-0 px-2.5 text-[11.5px]"
              >
                复制路径
              </button>
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
