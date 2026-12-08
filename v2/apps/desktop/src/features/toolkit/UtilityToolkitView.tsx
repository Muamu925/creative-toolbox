import {
  Camera,
  ClipboardCopy,
  ClipboardPaste,
  Copy,
  FileUp,
  FolderOpen,
  Image as ImageIcon,
  Link2,
  Pin,
  Pipette,
  Play,
  Plus,
  QrCode,
  ScanText,
  Search,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { AppleIconBadge } from "../../components/AppleIconBadge";
import { SegmentedTabs } from "../../components/SegmentedTabs";
import { LayoutGridCalculator } from "./LayoutGridCalculator";
import { pickFilesDialog, pickSinglePathDialog } from "../../lib/tauri";
import {
  addFileShelfItems,
  addHexColorSwatch,
  captureScreenOcr,
  captureSystemClipboard,
  cleanUrlTracking,
  copyClipboardText,
  deleteClipboardItem,
  deleteColorSwatch,
  deleteTextSnippet,
  getClipboardToolkit,
  getColorSwatches,
  getFileShelf,
  pickScreenColor,
  recognizeImageOcr,
  removeFileShelfItem,
  saveTextSnippet,
  toggleClipboardPin,
  toggleFileShelfPin,
  type ClipboardToolkitState,
  type ColorSwatch,
  type ShelfItemView,
  type VisionScanResult,
} from "../../lib/toolkit";

interface UtilityToolkitViewProps {
  platform?: string;
  onSendFilesToRunner: (files: string[], preferredPluginId?: string) => void;
  onNotify: (msg: string) => void;
}

type ToolkitPanel = "clipboard" | "shelf" | "color" | "ocr" | "grid";

function formatFileSize(bytes?: number | null): string {
  if (bytes == null) return "--";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function UtilityToolkitView({
  platform,
  onSendFilesToRunner,
  onNotify,
}: UtilityToolkitViewProps) {
  const isWindows = platform === "windows";
  const [panel, setPanel] = useState<ToolkitPanel>("clipboard");

  // Clipboard & Snippets
  const [clipState, setClipState] = useState<ClipboardToolkitState>({
    schema_version: 1,
    history: [],
    snippets: [],
  });
  const [clipQuery, setClipQuery] = useState("");
  const [rawUrl, setRawUrl] = useState("");
  const [cleanedUrlText, setCleanedUrlText] = useState<string | null>(null);
  const [newSnipTrigger, setNewSnipTrigger] = useState("");
  const [newSnipTitle, setNewSnipTitle] = useState("");
  const [newSnipBody, setNewSnipBody] = useState("");
  const [showAddSnippet, setShowAddSnippet] = useState(false);

  // File Shelf
  const [shelfItems, setShelfItems] = useState<ShelfItemView[]>([]);

  // Color Picker
  const [swatches, setSwatches] = useState<ColorSwatch[]>([]);
  const [hexInput, setHexInput] = useState("#007AFF");
  const [hexLabel, setHexLabel] = useState("");
  const [pickingColor, setPickingColor] = useState(false);

  // Offline Vision OCR & QR
  const [ocrResult, setOcrResult] = useState<VisionScanResult | null>(null);
  const [ocrBusy, setOcrBusy] = useState(false);

  useEffect(() => {
    void (async () => {
      try {
        const [clip, shelf, clr] = await Promise.all([
          getClipboardToolkit(),
          getFileShelf(),
          getColorSwatches(),
        ]);
        setClipState(clip);
        setShelfItems(shelf);
        setSwatches(clr);
      } catch (err) {
        onNotify(err instanceof Error ? err.message : "加载效率工具数据失败");
      }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const filteredHistory = useMemo(() => {
    const q = clipQuery.trim().toLowerCase();
    if (!q) return clipState.history;
    return clipState.history.filter(
      (i) =>
        i.content.toLowerCase().includes(q) ||
        i.preview.toLowerCase().includes(q)
    );
  }, [clipState.history, clipQuery]);

  const handleCaptureClipboard = async () => {
    try {
      const next = await captureSystemClipboard();
      setClipState(next);
      onNotify("已抓取当前系统剪贴板");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "读取系统剪贴板失败");
    }
  };

  const handleCopyPlain = async (text: string, label = "已复制纯文本") => {
    try {
      const next = await copyClipboardText(text, false);
      if (next.history.length > 0 || next.snippets.length > 0) {
        setClipState(next);
      }
      onNotify(label);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "复制失败");
    }
  };

  const handleCleanUrl = async () => {
    if (!rawUrl.trim()) return;
    try {
      const res = await cleanUrlTracking(rawUrl, true);
      setCleanedUrlText(res.cleaned);
      onNotify(
        res.removed_params > 0
          ? `已清除 ${res.removed_params} 项追踪参数并复制纯净链接`
          : "该链接不含常见追踪参数，已复制"
      );
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "链接清理失败");
    }
  };

  const handleSaveSnippet = async () => {
    try {
      const next = await saveTextSnippet({
        trigger: newSnipTrigger,
        title: newSnipTitle,
        body: newSnipBody,
      });
      setClipState(next);
      setNewSnipTrigger("");
      setNewSnipTitle("");
      setNewSnipBody("");
      setShowAddSnippet(false);
      onNotify("常用文本片段已保存");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "保存片段失败");
    }
  };

  const handleAddShelfFiles = async () => {
    try {
      const picked = await pickFilesDialog();
      if (picked.length === 0) return;
      const next = await addFileShelfItems(picked);
      setShelfItems(next);
      onNotify(`已暂存 ${picked.length} 个素材文件`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "添加暂存素材失败");
    }
  };

  const handlePickScreenColor = async () => {
    setPickingColor(true);
    try {
      const next = await pickScreenColor();
      setSwatches(next);
      if (next.length > 0) {
        onNotify(`已取色 ${next[0].hex}（${next[0].cmyk_css}）`);
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "调起系统取色器失败");
    } finally {
      setPickingColor(false);
    }
  };

  const handleAddHexSwatch = async () => {
    try {
      const next = await addHexColorSwatch(hexInput, hexLabel || undefined);
      setSwatches(next);
      setHexLabel("");
      onNotify(`已添加色卡 ${next[0]?.hex ?? hexInput}`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "色值格式无效");
    }
  };

  const handleCaptureScreenOcr = async () => {
    setOcrBusy(true);
    try {
      const res = await captureScreenOcr();
      if (!res) {
        onNotify("已取消截屏识别");
        return;
      }
      setOcrResult(res);
      if (res.text.trim()) {
        await copyClipboardText(res.text, true).then(setClipState).catch(() => {});
        onNotify(
          `识别完成（${res.lines.length} 行文字${
            res.barcodes.length > 0 ? `、${res.barcodes.length} 项码值` : ""
          }），已自动复制`
        );
      } else if (res.barcodes.length > 0) {
        await copyClipboardText(res.barcodes[0], true).then(setClipState).catch(() => {});
        onNotify(`已识别 ${res.barcodes.length} 项二维码/条码并复制`);
      } else {
        onNotify("截屏区域未检测到文字或二维码");
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "截屏识字失败");
    } finally {
      setOcrBusy(false);
    }
  };

  const handleImageFileOcr = async () => {
    try {
      const path = await pickSinglePathDialog(false);
      if (!path) return;
      setOcrBusy(true);
      const res = await recognizeImageOcr(path);
      setOcrResult(res);
      onNotify(
        `离线 Vision 识别完成：${res.lines.length} 行文字、${res.barcodes.length} 项码值`
      );
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "图片识别失败");
    } finally {
      setOcrBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedTabs
          id="utility-toolkit-panels"
          value={panel}
          onChange={(v) => setPanel(v as ToolkitPanel)}
          options={[
            { id: "clipboard", label: "剪贴板与文本" },
            { id: "shelf", label: "素材暂存架" },
            { id: "color", label: "屏幕取色器" },
            { id: "ocr", label: "截屏识字 OCR" },
            { id: "grid", label: "版面网格" },
          ]}
        />
      </div>

      {/* 1. Clipboard History + Clean URL + Text Snippets */}
      {panel === "clipboard" && (
        <div className="space-y-4">
          {/* Clean URL */}
          <section className="space-y-2">
            <h3 className="px-2 text-[12px] font-semibold text-[var(--ink-secondary)]">
              净化分享链接（去除追踪参数）
            </h3>
            <div className="apple-group-padded space-y-2.5 p-3.5">
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative min-w-[220px] flex-1">
                  <Link2
                    className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--ink-muted)]"
                    strokeWidth={1.8}
                  />
                  <input
                    value={rawUrl}
                    onChange={(e) => setRawUrl(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void handleCleanUrl();
                    }}
                    placeholder="粘贴带 utm_* / spm / vd_source / fbclid 的网址..."
                    className="apple-input w-full pl-8"
                  />
                </div>
                <button
                  type="button"
                  onClick={() => void handleCleanUrl()}
                  className="apple-btn apple-btn-primary h-8 px-3 text-[12px]"
                >
                  <Sparkles className="h-3.5 w-3.5" strokeWidth={1.9} />
                  <span>净化并复制</span>
                </button>
              </div>
              {cleanedUrlText && (
                <div className="flex items-center justify-between gap-2 rounded-[10px] bg-[var(--bg-pill-search)] px-3 py-2 text-[12px]">
                  <code className="truncate font-mono text-[var(--ink-primary)]">
                    {cleanedUrlText}
                  </code>
                  <button
                    type="button"
                    onClick={() => void handleCopyPlain(cleanedUrlText, "已复制纯净链接")}
                    className="apple-btn apple-btn-secondary h-7 shrink-0 px-2.5 text-[11.5px]"
                  >
                    <Copy className="h-3 w-3" />
                    <span>复制</span>
                  </button>
                </div>
              )}
            </div>
          </section>

          {/* Clipboard History */}
          <section className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2 px-2">
              <h3 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                剪贴板历史（{clipState.history.length}）
              </h3>
              <div className="flex items-center gap-2">
                <div className="relative">
                  <Search
                    className="pointer-events-none absolute top-1/2 left-2.5 h-3 w-3 -translate-y-1/2 text-[var(--ink-muted)]"
                    strokeWidth={1.8}
                  />
                  <input
                    value={clipQuery}
                    onChange={(e) => setClipQuery(e.target.value)}
                    placeholder="检索历史..."
                    className="apple-input h-7 w-40 pl-7 text-[11.5px]"
                  />
                </div>
                <button
                  type="button"
                  onClick={() => void handleCaptureClipboard()}
                  className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                >
                  <ClipboardPaste className="h-3.5 w-3.5" strokeWidth={1.8} />
                  <span>抓取当前剪贴板</span>
                </button>
              </div>
            </div>

            <div className="apple-group">
              {filteredHistory.length === 0 ? (
                <div className="px-4 py-6 text-center text-[12.5px] text-[var(--ink-muted)]">
                  暂无历史记录，点击右上角「抓取当前剪贴板」即可留存纯文本、色值或链接。
                </div>
              ) : (
                filteredHistory.map((item) => (
                  <div key={item.id} className="apple-row gap-3">
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        {item.pinned && (
                          <Pin className="h-3 w-3 shrink-0 text-[var(--apple-orange)]" />
                        )}
                        <span className="rounded bg-[var(--bg-pill-search)] px-1.5 py-0.5 text-[10px] font-medium uppercase text-[var(--ink-muted)]">
                          {item.kind}
                        </span>
                        <p className="truncate text-[13px] text-[var(--ink-primary)]">
                          {item.preview}
                        </p>
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void handleCopyPlain(item.content, "已复制纯文本到剪贴板")}
                        className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                      >
                        <ClipboardCopy className="h-3 w-3" />
                        <span>纯文本复制</span>
                      </button>
                      <button
                        type="button"
                        aria-label={item.pinned ? "取消置顶" : "置顶"}
                        onClick={() =>
                          void toggleClipboardPin(item.id)
                            .then(setClipState)
                            .catch((e) => onNotify(String(e)))
                        }
                        className="apple-btn apple-btn-secondary h-7 w-7 px-0"
                      >
                        <Pin
                          className={`h-3.5 w-3.5 ${
                            item.pinned ? "text-[var(--apple-orange)]" : "text-[var(--ink-muted)]"
                          }`}
                        />
                      </button>
                      <button
                        type="button"
                        aria-label="删除"
                        onClick={() =>
                          void deleteClipboardItem(item.id)
                            .then(setClipState)
                            .catch((e) => onNotify(String(e)))
                        }
                        className="apple-btn apple-btn-secondary h-7 w-7 px-0 text-[var(--ink-muted)] hover:text-[var(--apple-red)]"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                ))
              )}
            </div>
          </section>

          {/* Designer Text Snippets */}
          <section className="space-y-2">
            <div className="flex items-center justify-between px-2">
              <h3 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                设计/印前常用文本片段（{clipState.snippets.length}）
              </h3>
              <button
                type="button"
                onClick={() => setShowAddSnippet((v) => !v)}
                className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
              >
                <Plus className="h-3.5 w-3.5" />
                <span>{showAddSnippet ? "收起" : "新增片段"}</span>
              </button>
            </div>

            {showAddSnippet && (
              <div className="apple-group-padded space-y-2.5 p-3.5">
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                  <input
                    value={newSnipTrigger}
                    onChange={(e) => setNewSnipTrigger(e.target.value)}
                    placeholder="快捷码，如 ;bleed"
                    className="apple-input"
                  />
                  <input
                    value={newSnipTitle}
                    onChange={(e) => setNewSnipTitle(e.target.value)}
                    placeholder="片段标题"
                    className="apple-input sm:col-span-2"
                  />
                </div>
                <textarea
                  value={newSnipBody}
                  onChange={(e) => setNewSnipBody(e.target.value)}
                  rows={3}
                  placeholder="输入印前规范、交付清单、常用话术或色彩说明..."
                  className="apple-input w-full py-2"
                />
                <div className="flex justify-end">
                  <button
                    type="button"
                    onClick={() => void handleSaveSnippet()}
                    className="apple-btn apple-btn-primary h-8 px-3 text-[12px]"
                  >
                    保存片段
                  </button>
                </div>
              </div>
            )}

            <div className="apple-group">
              {clipState.snippets.map((snip) => (
                <div key={snip.id} className="apple-row items-start gap-3 py-3">
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex items-center gap-2">
                      <code className="rounded bg-[var(--bg-pill-search)] px-1.5 py-0.5 font-mono text-[11px] text-[var(--apple-blue-ink)]">
                        {snip.trigger}
                      </code>
                      <span className="text-[13px] font-medium text-[var(--ink-primary)]">
                        {snip.title}
                      </span>
                    </div>
                    <p className="whitespace-pre-line text-[12px] leading-relaxed text-[var(--ink-secondary)]">
                      {snip.body}
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => void handleCopyPlain(snip.body, `已复制「${snip.title}」`)}
                      className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                    >
                      <Copy className="h-3 w-3" />
                      <span>复制</span>
                    </button>
                    <button
                      type="button"
                      aria-label="删除片段"
                      onClick={() =>
                        void deleteTextSnippet(snip.id)
                          .then(setClipState)
                          .catch((e) => onNotify(String(e)))
                      }
                      className="apple-btn apple-btn-secondary h-7 w-7 px-0 text-[var(--ink-muted)] hover:text-[var(--apple-red)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </section>
        </div>
      )}

      {/* 2. File Shelf (Park files & dispatch to Plugin Runner / Batch Image Convert) */}
      {panel === "shelf" && (
        <section className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 px-2">
            <h3 className="text-[12px] font-semibold text-[var(--ink-secondary)]">
              设计素材暂存架（{shelfItems.length}）
            </h3>
            <div className="flex items-center gap-2">
              {shelfItems.filter((i) => i.exists && !i.is_dir).length > 0 && (
                <button
                  type="button"
                  onClick={() =>
                    onSendFilesToRunner(
                      shelfItems.filter((i) => i.exists && !i.is_dir).map((i) => i.path),
                      "image-batch-convert"
                    )
                  }
                  className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                >
                  <Play className="h-3 w-3 text-[var(--apple-blue)]" />
                  <span>全部送入批量转图</span>
                </button>
              )}
              <button
                type="button"
                onClick={() => void handleAddShelfFiles()}
                className="apple-btn apple-btn-primary h-7 px-3 text-[11.5px]"
              >
                <FileUp className="h-3.5 w-3.5" />
                <span>暂存文件</span>
              </button>
            </div>
          </div>

          <div className="apple-group">
            {shelfItems.length === 0 ? (
              <div className="px-4 py-8 text-center text-[12.5px] text-[var(--ink-muted)]">
                暂存架为空。可将高频使用的图片、SVG、AI 源文件暂存于此，随时一键送入「批量图片转换」或「图像转矢量」。
              </div>
            ) : (
              shelfItems.map((item) => (
                <div key={item.path} className="apple-row gap-3">
                  <AppleIconBadge
                    icon={item.is_dir ? FolderOpen : ImageIcon}
                    tone={item.exists ? "blue" : "graphite"}
                    size="sm"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      {item.pinned && (
                        <Pin className="h-3 w-3 shrink-0 text-[var(--apple-orange)]" />
                      )}
                      <span className="truncate text-[13px] font-medium text-[var(--ink-primary)]">
                        {item.file_name}
                      </span>
                      {item.extension && (
                        <span className="rounded bg-[var(--bg-pill-search)] px-1.5 py-0.5 text-[10px] uppercase text-[var(--ink-muted)]">
                          {item.extension}
                        </span>
                      )}
                      {!item.exists && (
                        <span className="text-[11px] text-[var(--apple-red)]">
                          文件已移动
                        </span>
                      )}
                    </div>
                    <p className="tabular-nums truncate text-[11.5px] text-[var(--ink-muted)]">
                      {formatFileSize(item.size_bytes)} · {item.path}
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5">
                    {item.exists && !item.is_dir && (
                      <button
                        type="button"
                        onClick={() => onSendFilesToRunner([item.path])}
                        className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                      >
                        <Play className="h-3 w-3" />
                        <span>送入插件</span>
                      </button>
                    )}
                    <button
                      type="button"
                      aria-label="复制路径"
                      onClick={() => void handleCopyPlain(item.path, "已复制文件路径")}
                      className="apple-btn apple-btn-secondary h-7 w-7 px-0"
                    >
                      <Copy className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      aria-label="置顶"
                      onClick={() =>
                        void toggleFileShelfPin(item.path)
                          .then(setShelfItems)
                          .catch((e) => onNotify(String(e)))
                      }
                      className="apple-btn apple-btn-secondary h-7 w-7 px-0"
                    >
                      <Pin
                        className={`h-3.5 w-3.5 ${
                          item.pinned ? "text-[var(--apple-orange)]" : "text-[var(--ink-muted)]"
                        }`}
                      />
                    </button>
                    <button
                      type="button"
                      aria-label="移除"
                      onClick={() =>
                        void removeFileShelfItem(item.path)
                          .then(setShelfItems)
                          .catch((e) => onNotify(String(e)))
                      }
                      className="apple-btn apple-btn-secondary h-7 w-7 px-0 text-[var(--ink-muted)] hover:text-[var(--apple-red)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>
        </section>
      )}

      {/* 3. Screen Color Picker & HEX/RGB/HSL/CMYK Swatches */}
      {panel === "color" && (
        <section className="space-y-4">
          <div className="apple-group-padded space-y-3 p-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <AppleIconBadge icon={Pipette} tone="pink" size="md" />
                <div>
                  <p className="text-[13.5px] font-semibold text-[var(--ink-primary)]">
                    {isWindows
                      ? "Windows 高 DPI 屏幕吸管与印刷 CMYK 换算"
                      : "macOS 原生屏幕取色与印刷 CMYK 换算"}
                  </p>
                  <p className="text-[11.5px] text-[var(--ink-muted)]">
                    {isWindows
                      ? "全屏像素级吸管实时预览 HEX/RGB（左键采样、右键/Esc 取消），自动换算印刷 CMYK"
                      : "调起系统颜色面板吸管，自动生成 HEX / RGB / HSL / 印刷 CMYK 色值并收藏"}
                  </p>
                </div>
              </div>
              <button
                type="button"
                disabled={pickingColor}
                onClick={() => void handlePickScreenColor()}
                className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
              >
                <Pipette className="h-3.5 w-3.5" />
                <span>{pickingColor ? "等待取色..." : "屏幕取色"}</span>
              </button>
            </div>

            <div className="flex flex-wrap items-center gap-2 border-t border-[var(--divider)] pt-3">
              <span
                className="h-7 w-7 shrink-0 rounded-[8px] border border-[var(--divider)]"
                style={{ backgroundColor: /^#[0-9a-fA-F]{3,6}$/.test(hexInput) ? hexInput : "#007AFF" }}
              />
              <input
                value={hexInput}
                onChange={(e) => setHexInput(e.target.value)}
                placeholder="#007AFF"
                className="apple-input w-28 font-mono text-[12px]"
              />
              <input
                value={hexLabel}
                onChange={(e) => setHexLabel(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleAddHexSwatch();
                }}
                placeholder="色卡名称（可选，如 品牌主蓝）"
                className="apple-input min-w-[160px] flex-1"
              />
              <button
                type="button"
                onClick={() => void handleAddHexSwatch()}
                className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
              >
                <Plus className="h-3.5 w-3.5" />
                <span>手动添加</span>
              </button>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            {swatches.length === 0 ? (
              <div className="apple-group-padded col-span-full px-4 py-8 text-center text-[12.5px] text-[var(--ink-muted)]">
                暂无色卡收藏。点击「屏幕取色」或输入 HEX 色值即可换算并收藏。
              </div>
            ) : (
              swatches.map((sw) => (
                <div
                  key={sw.id}
                  className="apple-group-padded flex flex-col gap-2.5 p-3.5"
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-2.5">
                      <span
                        className="h-9 w-9 shrink-0 rounded-[10px] border border-black/10 shadow-xs"
                        style={{ backgroundColor: sw.hex }}
                      />
                      <div className="min-w-0">
                        <p className="truncate text-[13px] font-semibold text-[var(--ink-primary)]">
                          {sw.label}
                        </p>
                        <p className="font-mono text-[11.5px] text-[var(--ink-muted)]">
                          {sw.hex}
                        </p>
                      </div>
                    </div>
                    <button
                      type="button"
                      aria-label="删除色卡"
                      onClick={() =>
                        void deleteColorSwatch(sw.id)
                          .then(setSwatches)
                          .catch((e) => onNotify(String(e)))
                      }
                      className="apple-btn apple-btn-secondary h-7 w-7 px-0 text-[var(--ink-muted)] hover:text-[var(--apple-red)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>

                  <div className="grid grid-cols-2 gap-1.5">
                    {[
                      { tag: "HEX", val: sw.hex },
                      { tag: "CMYK", val: sw.cmyk_css },
                      { tag: "RGB", val: sw.rgb_css },
                      { tag: "HSL", val: sw.hsl_css },
                    ].map((row) => (
                      <button
                        key={row.tag}
                        type="button"
                        onClick={() => void handleCopyPlain(row.val, `已复制 ${row.tag}：${row.val}`)}
                        className="flex items-center justify-between gap-1 rounded-[8px] bg-[var(--bg-pill-search)] px-2 py-1.5 text-left transition-colors hover:bg-[var(--bg-row-hover)]"
                      >
                        <span className="text-[10px] font-semibold text-[var(--ink-muted)]">
                          {row.tag}
                        </span>
                        <span className="truncate font-mono text-[11px] text-[var(--ink-primary)]">
                          {row.val}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              ))
            )}
          </div>
        </section>
      )}

      {/* 4. Offline Vision OCR & QR / Barcode Reader */}
      {panel === "ocr" && (
        <section className="space-y-4">
          <div className="apple-group-padded flex flex-wrap items-center justify-between gap-3 p-4">
            <div className="flex items-center gap-2.5">
              <AppleIconBadge icon={ScanText} tone="indigo" size="md" />
              <div>
                <p className="text-[13.5px] font-semibold text-[var(--ink-primary)]">
                  {isWindows
                    ? "离线 Windows 一步框选截屏识字"
                    : "离线 Vision 截屏识字与二维码解析"}
                </p>
                <p className="text-[11.5px] text-[var(--ink-muted)]">
                  {isWindows
                    ? "自动唤起系统框选截屏并交由本机 WinRT OcrEngine 离线识别，无需联网上传"
                    : "纯本机 Apple Vision 引擎（简繁中文 + 英文 + QR/条码），无需联网上传图片"}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={ocrBusy}
                onClick={() => void handleImageFileOcr()}
                className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
              >
                <ImageIcon className="h-3.5 w-3.5" />
                <span>识别本地图片</span>
              </button>
              <button
                type="button"
                disabled={ocrBusy}
                onClick={() => void handleCaptureScreenOcr()}
                className="apple-btn apple-btn-primary h-8 px-3.5 text-[12px]"
              >
                <Camera className="h-3.5 w-3.5" />
                <span>
                  {ocrBusy ? "等待框选识别..." : "框选截屏识别"}
                </span>
              </button>
            </div>
          </div>

          {ocrResult && (
            <div className="space-y-3">
              {ocrResult.barcodes.length > 0 && (
                <div className="apple-group">
                  {ocrResult.barcodes.map((code, idx) => (
                    <div key={`${code}-${idx}`} className="apple-row gap-3">
                      <AppleIconBadge icon={QrCode} tone="green" size="sm" />
                      <code className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-[var(--ink-primary)]">
                        {code}
                      </code>
                      <button
                        type="button"
                        onClick={() => void handleCopyPlain(code, "已复制码值内容")}
                        className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                      >
                        <Copy className="h-3 w-3" />
                        <span>复制</span>
                      </button>
                    </div>
                  ))}
                </div>
              )}

              <div className="apple-group-padded space-y-2 p-3.5">
                <div className="flex items-center justify-between">
                  <span className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                    识别文本（{ocrResult.lines.length} 行）
                  </span>
                  <button
                    type="button"
                    disabled={!ocrResult.text.trim()}
                    onClick={() => void handleCopyPlain(ocrResult.text, "已复制识别全文")}
                    className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
                  >
                    <Copy className="h-3 w-3" />
                    <span>复制全文</span>
                  </button>
                </div>
                <textarea
                  value={ocrResult.text}
                  onChange={(e) =>
                    setOcrResult({ ...ocrResult, text: e.target.value })
                  }
                  rows={8}
                  placeholder="未识别到文字..."
                  className="apple-input w-full py-2 font-sans text-[13px] leading-relaxed"
                />
              </div>
            </div>
          )}
        </section>
      )}

      {/* 5. Layout Grid System Subdivision Calculator */}
      {panel === "grid" && <LayoutGridCalculator onNotify={onNotify} />}
    </div>
  );
}
