import {
  CheckSquare,
  Code2,
  FileArchive,
  FolderOpen,
  HardDrive,
  Palette,
  RefreshCw,
  ShieldCheck,
  Square,
  Trash2,
  Wrench,
} from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import {
  executeStorageCleanup,
  scanStorageCleanup,
  type CleanerGroup,
  type StorageCleanupScan,
} from "../../lib/cleaner";
import type { SystemHealthSnapshot } from "../../lib/system";

interface StorageCleanerViewProps {
  systemHealth: SystemHealthSnapshot | null;
  onRefreshSystem: () => void;
  onNotify: (msg: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function groupBadge(group: CleanerGroup): {
  icon: typeof Palette;
  tone: "pink" | "blue" | "purple" | "graphite";
} {
  switch (group) {
    case "creative":
      return { icon: Palette, tone: "pink" };
    case "system":
      return { icon: Wrench, tone: "blue" };
    case "developer":
      return { icon: Code2, tone: "purple" };
    case "trash":
      return { icon: Trash2, tone: "graphite" };
  }
}

export function StorageCleanerView({
  systemHealth,
  onRefreshSystem,
  onNotify,
}: StorageCleanerViewProps) {
  const [scan, setScan] = useState<StorageCleanupScan | null>(null);
  const [scanning, setScanning] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [selectedCategoryIds, setSelectedCategoryIds] = useState<Set<string>>(
    new Set()
  );
  const [selectedLargePaths, setSelectedLargePaths] = useState<Set<string>>(
    new Set()
  );
  const [lastReportText, setLastReportText] = useState<string | null>(null);
  const isWindows = systemHealth?.platform === "windows";
  const trashLabel = isWindows ? "回收站" : "废纸篓";

  const runScan = async () => {
    setScanning(true);
    try {
      const result = await scanStorageCleanup(100);
      setScan(result);
      const defaults = new Set<string>();
      for (const cat of result.categories) {
        if (cat.default_selected && cat.trash_safe && cat.total_bytes > 0) {
          defaults.add(cat.id);
        }
      }
      setSelectedCategoryIds(defaults);
      setSelectedLargePaths(new Set());
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "储存扫描失败");
    } finally {
      setScanning(false);
    }
  };

  useEffect(() => {
    void runScan();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const selectedBytes = useMemo(() => {
    if (!scan) return 0;
    let total = 0;
    for (const cat of scan.categories) {
      if (selectedCategoryIds.has(cat.id)) {
        total += cat.total_bytes;
      }
    }
    for (const f of scan.large_files) {
      if (selectedLargePaths.has(f.path)) {
        total += f.size_bytes;
      }
    }
    return total;
  }, [scan, selectedCategoryIds, selectedLargePaths]);

  const toggleCategory = (id: string) => {
    setSelectedCategoryIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleLargeFile = (path: string) => {
    setSelectedLargePaths((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  };

  const handleCleanup = async (dryRun: boolean) => {
    const cats = Array.from(selectedCategoryIds);
    const files = Array.from(selectedLargePaths);
    if (cats.length === 0 && files.length === 0) {
      onNotify("请先勾选至少一项待清理缓存或大文件");
      return;
    }
    setCleaning(true);
    try {
      const report = await executeStorageCleanup(cats, files, dryRun);
      if (dryRun) {
        const msg = `预演结果：将安全移入${trashLabel} ${report.moved_to_trash_count} 项，预计释放 ${formatBytes(report.freed_bytes)}`;
        setLastReportText(msg);
        onNotify(msg);
      } else {
        const msg = `已安全移入${trashLabel} ${report.moved_to_trash_count} 项，释放 ${formatBytes(report.freed_bytes)}（可在${trashLabel}中还原）`;
        setLastReportText(msg);
        onNotify(msg);
        await runScan();
        onRefreshSystem();
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "执行清理失败");
    } finally {
      setCleaning(false);
    }
  };

  const diskTotal = systemHealth?.disk_total_bytes ?? 0;
  const diskUsed = systemHealth?.disk_used_bytes ?? 0;
  const diskAvail = systemHealth?.disk_available_bytes ?? 0;
  const creativeBytes = scan?.creative_bytes ?? 0;
  const sysDevBytes = (scan?.system_bytes ?? 0) + (scan?.developer_bytes ?? 0);
  const usedBasePct =
    diskTotal > 0
      ? Math.min(100, Math.max(0, ((diskUsed - creativeBytes - sysDevBytes) / diskTotal) * 100))
      : 0;
  const creativePct =
    diskTotal > 0 ? Math.min(100 - usedBasePct, (creativeBytes / diskTotal) * 100) : 0;
  const sysDevPct =
    diskTotal > 0
      ? Math.min(100 - usedBasePct - creativePct, (sysDevBytes / diskTotal) * 100)
      : 0;

  return (
    <div className="space-y-5">
      {/* Segmented Storage Breakdown Card (Watermelon Credit-Usage-Card inspired) */}
      <section className="apple-group-padded space-y-4 p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <AppleIconBadge icon={HardDrive} tone="teal" size="lg" />
            <div>
              <h2 className="text-[15px] font-semibold tracking-[-0.015em] text-[var(--ink-primary)]">
                {isWindows ? "Windows 安全储存清理" : "macOS 安全储存清理"}
              </h2>
              <p className="mt-0.5 tabular-nums text-[12px] text-[var(--ink-secondary)]">
                可释放缓存 {formatBytes(scan?.total_reclaimable_bytes ?? 0)}
                {diskAvail > 0 ? ` · 磁盘可用 ${formatBytes(diskAvail)}` : ""}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void runScan()}
              disabled={scanning || cleaning}
              className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${scanning ? "animate-spin" : ""}`}
                strokeWidth={1.9}
              />
              <span>{scanning ? "扫描中…" : "重新扫描"}</span>
            </button>
            <button
              type="button"
              onClick={() => void handleCleanup(true)}
              disabled={scanning || cleaning || selectedBytes === 0}
              className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
            >
              预演检查
            </button>
            <button
              type="button"
              onClick={() => void handleCleanup(false)}
              disabled={scanning || cleaning || selectedBytes === 0}
              className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
            >
              <Trash2 className="h-3.5 w-3.5" strokeWidth={1.9} />
              <span className="tabular-nums">
                {cleaning
                  ? "清理中…"
                  : `移入${trashLabel} (${formatBytes(selectedBytes)})`}
              </span>
            </button>
          </div>
        </div>

        {/* Multi-segment capacity bar */}
        {diskTotal > 0 && (
          <div className="space-y-2">
            <div className="flex h-3 w-full overflow-hidden rounded-full bg-[var(--bg-pill-search)]">
              <motion.div
                initial={{ width: 0 }}
                animate={{ width: `${usedBasePct}%` }}
                transition={{ duration: 0.45, ease: [0.22, 1, 0.36, 1] }}
                className="h-full bg-[var(--ink-muted)]/45"
              />
              <motion.div
                initial={{ width: 0 }}
                animate={{ width: `${creativePct}%` }}
                transition={{ duration: 0.45, ease: [0.22, 1, 0.36, 1] }}
                className="h-full bg-[var(--apple-pink)]"
              />
              <motion.div
                initial={{ width: 0 }}
                animate={{ width: `${sysDevPct}%` }}
                transition={{ duration: 0.45, ease: [0.22, 1, 0.36, 1] }}
                className="h-full bg-[var(--apple-orange)]"
              />
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 text-[11.5px] text-[var(--ink-secondary)]">
              <div className="flex flex-wrap items-center gap-3.5">
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[var(--apple-pink)]" />
                  <span className="tabular-nums">
                    创意缓存 {formatBytes(creativeBytes)}
                  </span>
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[var(--apple-orange)]" />
                  <span className="tabular-nums">
                    系统与开发缓存 {formatBytes(sysDevBytes)}
                  </span>
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-[var(--ink-muted)]/45" />
                  <span className="tabular-nums">
                    总容量 {formatBytes(diskTotal)}
                  </span>
                </span>
              </div>
              <span className="inline-flex items-center gap-1 text-[var(--apple-green)]">
                <ShieldCheck className="h-3.5 w-3.5" strokeWidth={2} />
                <span>移入{trashLabel}可还原 · 绝不触碰系统目录</span>
              </span>
            </div>
          </div>
        )}

        {lastReportText && (
          <p className="rounded-[12px] bg-[var(--apple-blue-soft)] px-3 py-2 text-[12px] text-[var(--apple-blue-ink)]">
            {lastReportText}
          </p>
        )}
      </section>

      {/* Cache Categories Inset Group */}
      <section className="space-y-2">
        <h2 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
          缓存分类（设计师与系统安全白名单）
        </h2>
        <div className="apple-group">
          {(scan?.categories ?? []).map((cat) => {
            const badge = groupBadge(cat.group);
            const checked = selectedCategoryIds.has(cat.id);
            const selectable = cat.trash_safe && cat.total_bytes > 0;
            return (
              <div
                key={cat.id}
                onClick={() => selectable && toggleCategory(cat.id)}
                className={`apple-row justify-between gap-4 ${
                  selectable ? "cursor-pointer" : "opacity-75"
                }`}
              >
                <div className="flex min-w-0 items-center gap-3">
                  {selectable ? (
                    checked ? (
                      <CheckSquare
                        className="h-4 w-4 shrink-0 text-[var(--apple-blue)]"
                        strokeWidth={2}
                      />
                    ) : (
                      <Square
                        className="h-4 w-4 shrink-0 text-[var(--ink-muted)]"
                        strokeWidth={1.8}
                      />
                    )
                  ) : (
                    <FolderOpen
                      className="h-4 w-4 shrink-0 text-[var(--ink-muted)]"
                      strokeWidth={1.8}
                    />
                  )}
                  <AppleIconBadge icon={badge.icon} tone={badge.tone} size="md" />
                  <div className="min-w-0">
                    <p className="truncate text-[13px] font-medium text-[var(--ink-primary)]">
                      {cat.title}
                    </p>
                    <p className="truncate text-[11.5px] text-[var(--ink-secondary)]">
                      {cat.description}
                    </p>
                  </div>
                </div>
                <div className="shrink-0 text-right tabular-nums">
                  <p className="text-[13px] font-semibold text-[var(--ink-primary)]">
                    {formatBytes(cat.total_bytes)}
                  </p>
                  <p className="text-[11px] text-[var(--ink-muted)]">
                    {cat.item_count} 项
                  </p>
                </div>
              </div>
            );
          })}
          {!scanning && (!scan || scan.categories.length === 0) && (
            <div className="apple-row justify-center py-6 text-[12.5px] text-[var(--ink-muted)]">
              点击「重新扫描」统计本机缓存占用
            </div>
          )}
        </div>
      </section>

      {/* Large Files Scanner (Downloads & Desktop >= 100 MB) */}
      <section className="space-y-2">
        <div className="flex items-center justify-between px-2">
          <h2 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
            下载与桌面大文件（≥ 100 MB）
          </h2>
          <span className="tabular-nums text-[11.5px] text-[var(--ink-muted)]">
            {scan?.large_files.length ?? 0} 个文件
          </span>
        </div>
        <div className="apple-group">
          {(scan?.large_files ?? []).slice(0, 15).map((file) => {
            const checked = selectedLargePaths.has(file.path);
            return (
              <div
                key={file.path}
                onClick={() => toggleLargeFile(file.path)}
                className="apple-row cursor-pointer justify-between gap-3"
              >
                <div className="flex min-w-0 items-center gap-3">
                  {checked ? (
                    <CheckSquare
                      className="h-4 w-4 shrink-0 text-[var(--apple-blue)]"
                      strokeWidth={2}
                    />
                  ) : (
                    <Square
                      className="h-4 w-4 shrink-0 text-[var(--ink-muted)]"
                      strokeWidth={1.8}
                    />
                  )}
                  <AppleIconBadge icon={FileArchive} tone="orange" size="sm" />
                  <div className="min-w-0">
                    <p className="truncate text-[13px] font-medium text-[var(--ink-primary)]">
                      {file.file_name}
                    </p>
                    <p
                      title={file.path}
                      className="truncate font-mono text-[11px] text-[var(--ink-muted)]"
                    >
                      {file.kind} · {file.path}
                    </p>
                  </div>
                </div>
                <span className="shrink-0 tabular-nums text-[12.5px] font-semibold text-[var(--ink-primary)]">
                  {formatBytes(file.size_bytes)}
                </span>
              </div>
            );
          })}
          {!scanning && (!scan || scan.large_files.length === 0) && (
            <div className="apple-row justify-center py-5 text-[12px] text-[var(--ink-muted)]">
              下载与桌面目录中未发现超过 100 MB 的大文件
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
