import {
  CheckCircle2,
  Cpu,
  ImageDown,
  Lock,
  Sparkles,
  Spline,
  Wand2,
} from "lucide-react";
import {
  type AspectMode,
  easeInOutCubic,
  easeOutBack,
  easeOutCubic,
  lerp,
  prog,
  sceneEnvelope,
  springOut,
} from "../engine/timeline";

interface SceneProps {
  t: number;
  aspect: AspectMode;
}

const STREAM_REPLY =
  "已定位 3 处印前细节：主标题距裁切线不足 3mm；副标含 RGB 专色需转为 CMYK；检测到 1 款未激活字体，已在字体架为你高亮准备临时加载。";

export function SceneAiAndBatch({ t, aspect }: SceneProps) {
  const env = sceneEnvelope(t, 24.5, 31.5, 0.45, 0.45);
  if (env <= 0.001) return null;

  const isPortrait = aspect === "9:16";

  // Mechanical Apple keycaps Cmd + J press down at 24.85s & 25.05s
  const cmdPress =
    prog(t, 24.82, 24.94) - prog(t, 25.25, 25.45) * 0.85;
  const jPress =
    prog(t, 25.02, 25.14) - prog(t, 25.35, 25.55) * 0.85;
  const keycapBadgeP = easeOutBack(prog(t, 24.55, 25.05), 1.4);

  // Main two Liquid Glass panels enter right after Cmd+J
  const aiPanelP = springOut(prog(t, 25.18, 26.05));
  const batchPanelP = springOut(prog(t, 25.52, 26.45));

  // Streaming AI reply text
  const streamP = prog(t, 25.95, 28.55);
  const visibleChars = Math.floor(streamP * STREAM_REPLY.length);
  const replyText = STREAM_REPLY.slice(0, visibleChars);
  const thinkingDone = t >= 26.05;

  // Batch WebP progress & VTracer SVG path stroke draw
  const webpP = easeInOutCubic(prog(t, 26.25, 28.88));
  const webpCount = Math.min(24, Math.max(1, Math.round(webpP * 24)));
  const svgDrawP = easeOutCubic(prog(t, 26.65, 29.15));
  const doneBadgeP = springOut(prog(t, 28.88, 29.45));

  return (
    <div
      className="absolute inset-0 overflow-hidden"
      style={{
        opacity: env,
        background:
          "radial-gradient(700px 520px at 20% 22%, rgba(88,86,214,0.14), transparent 72%), radial-gradient(640px 500px at 84% 78%, rgba(0,122,255,0.13), transparent 72%), #f7f9fd",
      }}
    >
      <div
        className={`relative flex h-full w-full flex-col items-center justify-center ${
          isPortrait ? "px-10 py-14" : "px-16 py-12"
        }`}
      >
        {/* Top Header + Interactive Keycap Shortcut */}
        <div
          className={`flex w-full flex-col items-center text-center ${
            isPortrait ? "mb-9" : "mb-10"
          }`}
          style={{
            opacity: Math.min(1, keycapBadgeP * 1.4),
            transform: `translate3d(0, ${(1 - Math.min(1, keycapBadgeP)) * 22}px, 0)`,
          }}
        >
          <div className="mb-4 flex items-center gap-3">
            {/* Tactile 3D Apple Keycap: Cmd */}
            <div
              className="flex h-13 min-w-[54px] items-center justify-center rounded-[14px] border border-white/95 bg-gradient-to-b from-white to-[#eef1f8] px-3.5 text-[24px] font-semibold text-[#1d1d1f]"
              style={{
                transform: `translate3d(0, ${Math.max(0, cmdPress) * 5}px, 0) scale(${
                  1 - Math.max(0, cmdPress) * 0.04
                })`,
                boxShadow:
                  cmdPress > 0.25
                    ? "0 2px 6px rgba(0,122,255,0.32), 0 0 0 2px rgba(0,122,255,0.45), inset 0 1px 0 #fff"
                    : "0 7px 0 #d5dbe6, 0 12px 24px -6px rgba(15,23,42,0.18), inset 0 1px 0 #fff",
              }}
            >
              ⌘
            </div>
            <span className="text-[20px] font-semibold text-[#8e8e93]">+</span>
            {/* Tactile 3D Apple Keycap: J */}
            <div
              className="flex h-13 min-w-[54px] items-center justify-center rounded-[14px] border border-white/95 bg-gradient-to-b from-white to-[#eef1f8] px-3.5 font-mono text-[23px] font-bold text-[#007aff]"
              style={{
                transform: `translate3d(0, ${Math.max(0, jPress) * 5}px, 0) scale(${
                  1 - Math.max(0, jPress) * 0.04
                })`,
                boxShadow:
                  jPress > 0.25
                    ? "0 2px 6px rgba(0,122,255,0.35), 0 0 0 2px rgba(0,122,255,0.5), inset 0 1px 0 #fff"
                    : "0 7px 0 #d5dbe6, 0 12px 24px -6px rgba(15,23,42,0.18), inset 0 1px 0 #fff",
              }}
            >
              J
            </div>
            <span className="lg-pill-light ml-2 inline-flex items-center gap-2 rounded-full px-4 py-2 text-[17px] font-semibold text-[#5856d6]">
              <Sparkles className="h-4 w-4" />
              全局秒呼 AI 助手 · 离线批处理
            </span>
          </div>

          <h2
            className={`font-semibold tracking-[-0.03em] text-[#1d1d1f] ${
              isPortrait ? "text-[56px] leading-[1.12]" : "text-[60px] leading-[1.08]"
            }`}
          >
            懂设计的桌面 AI ·{" "}
            <span className="bg-gradient-to-r from-[#5856d6] to-[#007aff] bg-clip-text text-transparent">
              毫秒级离线批处理
            </span>
          </h2>
        </div>

        {/* Main Split Composition */}
        <div
          className={`grid w-full items-stretch gap-7 ${
            isPortrait
              ? "max-w-[940px] grid-cols-1"
              : "max-w-[1540px] grid-cols-12"
          }`}
        >
          {/* Left Panel: Floating Liquid Glass AI Assistant */}
          <div
            className={`lg-window flex flex-col justify-between rounded-[32px] p-8 ${
              isPortrait ? "" : "col-span-7"
            }`}
            style={{
              opacity: Math.min(1, aiPanelP * 1.3),
              transform: `translate3d(0, ${(1 - aiPanelP) * 38}px, 0) scale(${
                0.95 + aiPanelP * 0.05
              })`,
            }}
          >
            <div>
              {/* Window Titlebar */}
              <div className="flex items-center justify-between border-b border-black/[0.06] pb-5">
                <div className="flex items-center gap-3.5">
                  <div className="flex h-12 w-12 items-center justify-center rounded-[15px] bg-gradient-to-br from-[#5856d6] to-[#007aff] text-white shadow-[0_10px_24px_-6px_rgba(88,86,214,0.5)]">
                    <Sparkles className="h-6 w-6" />
                  </div>
                  <div>
                    <p className="text-[22px] font-semibold text-[#1d1d1f]">
                      常驻桌面 AI 助手
                    </p>
                    <p className="text-[14.5px] text-[#636366]">
                      独立置顶玻璃窗 · 支持贴图 OCR 与印前诊断
                    </p>
                  </div>
                </div>
                <span className="rounded-full bg-[#5856d6]/12 px-3.5 py-1.5 font-mono text-[14px] font-semibold text-[#5856d6]">
                  DeepSeek Reasoner
                </span>
              </div>

              {/* User Prompt Bubble */}
              <div className="mt-6 flex justify-end">
                <div className="max-w-[85%] rounded-[22px] rounded-tr-[6px] bg-[#007aff] px-5 py-3.5 text-[19px] font-medium text-white shadow-[0_12px_24px_-8px_rgba(0,122,255,0.45)]">
                  帮我检查当前海报错印风险，并整理导出清单
                </div>
              </div>

              {/* Collapsible Deep Thinking Accordion */}
              <div className="mt-5 rounded-[20px] border border-[#5856d6]/20 bg-[#5856d6]/[0.055] p-4">
                <div className="flex items-center justify-between text-[15px] font-semibold text-[#5856d6]">
                  <span className="inline-flex items-center gap-2">
                    <Cpu className="h-4 w-4" />
                    {thinkingDone
                      ? "深度思考完成 · 用时 1.2s"
                      : "深度推理中…"}
                  </span>
                  <span className="font-mono text-[13px] text-[#5856d6]/75">
                    BLEED / CMYK / FONT
                  </span>
                </div>
                <p className="mt-2 text-[15px] leading-relaxed text-[#48484a]">
                  已比对画板 300 DPI 出血规范、专色通道覆盖率与当前本机已激活字库清单。
                </p>
              </div>

              {/* Streaming Assistant Output */}
              <div className="lg-card mt-5 rounded-[22px] p-5">
                <p className="min-h-[96px] text-[20px] leading-[1.6] font-medium text-[#1d1d1f]">
                  {replyText}
                  {streamP < 0.99 && (
                    <span
                      className="ml-1 inline-block h-[22px] w-[3px] translate-y-[4px] rounded-full bg-[#007aff]"
                      style={{ opacity: Math.sin(t * 14) > -0.2 ? 1 : 0.15 }}
                    />
                  )}
                </p>
              </div>
            </div>

            {/* Bottom BYOK Privacy Strip */}
            <div className="mt-6 flex flex-wrap items-center justify-between gap-3 border-t border-black/[0.06] pt-4 text-[14.5px] text-[#636366]">
              <span className="inline-flex items-center gap-1.5 font-medium text-[#1d1d1f]">
                <Lock className="h-4 w-4 text-[#248a3d]" />
                BYOK 密钥本地加密 · 零中转
              </span>
              <span className="font-mono text-[13.5px] text-[#8e8e93]">
                OpenAI · Claude · DeepSeek · Ollama
              </span>
            </div>
          </div>

          {/* Right Panel: Local Offline Batch & VTracer SVG */}
          <div
            className={`flex flex-col gap-6 ${
              isPortrait ? "" : "col-span-5"
            }`}
            style={{
              opacity: Math.min(1, batchPanelP * 1.3),
              transform: `translate3d(0, ${(1 - batchPanelP) * 44}px, 0) scale(${
                0.95 + batchPanelP * 0.05
              })`,
            }}
          >
            {/* Card 1: Batch Image to WebP */}
            <div className="lg-window rounded-[30px] p-7">
              <div className="flex items-center justify-between gap-3">
                <div className="flex items-center gap-3.5">
                  <div className="flex h-12 w-12 items-center justify-center rounded-[15px] bg-[#007aff]/12 text-[#007aff]">
                    <ImageDown className="h-6 w-6" />
                  </div>
                  <div>
                    <p className="text-[21px] font-semibold text-[#1d1d1f]">
                      批量转 WebP 极速压缩
                    </p>
                    <p className="text-[14.5px] text-[#636366]">
                      纯本地 Rust 多线程 · 原稿不出本机
                    </p>
                  </div>
                </div>
                {t >= 28.88 && (
                  <span
                    className="inline-flex items-center gap-1.5 rounded-full bg-[#248a3d] px-3.5 py-1.5 text-[14px] font-semibold text-white"
                    style={{ transform: `scale(${doneBadgeP})` }}
                  >
                    <CheckCircle2 className="h-4 w-4" />
                    0.8s
                  </span>
                )}
              </div>

              <div className="mt-5 flex items-baseline justify-between">
                <span className="tabular-nums text-[17px] font-medium text-[#636366]">
                  已处理 {webpCount} / 24 张海报切片
                </span>
                <span className="tabular-nums font-mono text-[26px] font-bold text-[#007aff]">
                  {Math.round(webpP * 100)}%
                </span>
              </div>

              <div className="mt-3 h-4 w-full overflow-hidden rounded-full bg-black/[0.06]">
                <div
                  className="h-full rounded-full bg-gradient-to-r from-[#007aff] to-[#30b0c7]"
                  style={{ width: `${webpP * 100}%` }}
                />
              </div>

              <div className="mt-4 flex items-center justify-between text-[14.5px] text-[#636366]">
                <span>总体积 148 MB → {lerp(148, 31.4, webpP).toFixed(1)} MB</span>
                <span className="font-semibold text-[#248a3d]">
                  瘦身 -{Math.round(webpP * 79)}%
                </span>
              </div>
            </div>

            {/* Card 2: VTracer Bitmap -> Clean Vector SVG */}
            <div className="lg-window flex flex-1 flex-col justify-between rounded-[30px] p-7">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-3.5">
                  <div className="flex h-12 w-12 items-center justify-center rounded-[15px] bg-[#ff9500]/14 text-[#d97706]">
                    <Spline className="h-6 w-6" />
                  </div>
                  <div>
                    <p className="text-[21px] font-semibold text-[#1d1d1f]">
                      VTracer 位图转 SVG 矢量
                    </p>
                    <p className="text-[14.5px] text-[#636366]">
                      自动拟合平滑贝塞尔路径
                    </p>
                  </div>
                </div>
                <Wand2 className="h-5 w-5 text-[#ff9500]" />
              </div>

              {/* Animated Vector Path Tracing Preview */}
              <div className="drafting-grid relative mt-5 flex h-[142px] items-center justify-center overflow-hidden rounded-[20px] border border-[#007aff]/15 bg-white/80">
                <svg viewBox="0 0 360 120" className="h-full w-full">
                  {/* Soft ghost bitmap silhouette */}
                  <path
                    d="M52 88 C72 22, 132 22, 152 88 C172 26, 232 26, 252 88 L308 32"
                    fill="none"
                    stroke="rgba(15, 23, 42, 0.08)"
                    strokeWidth="12"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                  {/* Live traced crisp vector curve */}
                  <path
                    d="M52 88 C72 22, 132 22, 152 88 C172 26, 232 26, 252 88 L308 32"
                    fill="none"
                    stroke="#007aff"
                    strokeWidth="4.2"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeDasharray="420"
                    strokeDashoffset={lerp(420, 0, svgDrawP)}
                  />
                  {/* Anchor nodes popping in sequentially */}
                  {[
                    { x: 52, y: 88, at: 0.05 },
                    { x: 102, y: 38, at: 0.3 },
                    { x: 152, y: 88, at: 0.52 },
                    { x: 202, y: 41, at: 0.72 },
                    { x: 252, y: 88, at: 0.88 },
                    { x: 308, y: 32, at: 0.96 },
                  ].map((pt) => {
                    const visible = svgDrawP >= pt.at;
                    return (
                      <rect
                        key={`${pt.x}-${pt.y}`}
                        x={pt.x - 5}
                        y={pt.y - 5}
                        width="10"
                        height="10"
                        rx="2"
                        fill="#ffffff"
                        stroke="#007aff"
                        strokeWidth="2.5"
                        style={{ opacity: visible ? 1 : 0 }}
                      />
                    );
                  })}
                </svg>
                <span className="absolute right-3 bottom-2.5 rounded-full bg-white/90 px-3 py-1 font-mono text-[12.5px] font-semibold text-[#007aff] shadow-sm">
                  {svgDrawP < 0.96
                    ? `拟合节点 ${Math.round(svgDrawP * 42)} / 42`
                    : "SVG 已就绪 · 可直接拖入 Ai"}
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
