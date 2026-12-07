import {
  CheckCircle2,
  HardDrive,
  Layers,
  Pipette,
  ScanText,
  ShieldCheck,
  Trash2,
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

const EVIDENCE_STEPS = [
  { code: "L0", label: "规则与路径绑定", at: 13.5 },
  { code: "L1", label: "原宿主静默保存", at: 14.15 },
  { code: "L2", label: "磁盘 mtime 落盘", at: 14.8 },
  { code: "L3", label: "重开文件已核验", at: 15.45 },
];

const SWATCHES = [
  { hex: "#007AFF", cmyk: "C100 M52 Y0 K0", name: "Apple Cobalt" },
  { hex: "#FF6B00", cmyk: "C0 M58 Y100 K0", name: "印前主橙" },
  { hex: "#248A3D", cmyk: "C74 M0 Y56 K46", name: "安全翡翠" },
  { hex: "#1D1D1F", cmyk: "C70 M65 Y64 K88", name: "深碳黑" },
];

export function SceneDesignMagic({ t, aspect }: SceneProps) {
  const env = sceneEnvelope(t, 13.0, 24.5, 0.45, 0.5);
  if (env <= 0.001) return null;

  const isPortrait = aspect === "9:16";

  // 3 tightly choreographed macro beats inside Scene 3
  const beatA = sceneEnvelope(t, 13.0, 16.85, 0.35, 0.35);
  const beatB = sceneEnvelope(t, 16.75, 20.85, 0.38, 0.38);
  const beatC = sceneEnvelope(t, 20.75, 24.5, 0.38, 0.45);

  // Beat B: Vector outline -> live editable typography scan progress
  const scanP = easeInOutCubic(prog(t, 17.55, 19.35));
  const badgeMorphP = springOut(prog(t, 19.15, 20.0));

  // Beat C: Safe storage cleanup sweep & swatch fan
  const cleanP = easeInOutCubic(prog(t, 21.45, 22.85));
  const swatchP = easeOutBack(prog(t, 22.45, 23.45), 1.35);

  return (
    <div
      className="absolute inset-0 overflow-hidden"
      style={{
        opacity: env,
        background:
          "radial-gradient(620px 460px at 84% 16%, rgba(0,122,255,0.14), transparent 72%), radial-gradient(600px 480px at 14% 86%, rgba(52,199,89,0.12), transparent 72%), #f8fafd",
      }}
    >
      {/* Top Scene Chapter Indicator */}
      <div
        className={`absolute right-0 left-0 z-20 flex flex-col items-center text-center ${
          isPortrait ? "top-24 px-10" : "top-12 px-16"
        }`}
      >
        <div className="lg-pill-light inline-flex items-center gap-3 rounded-full px-5 py-2 text-[17px] font-semibold">
          <span
            className={
              beatA > 0.35 ? "text-[#248a3d]" : "text-[#8e8e93]"
            }
          >
            01 自动保存证据
          </span>
          <span className="text-black/15">·</span>
          <span
            className={
              beatB > 0.35 ? "text-[#007aff]" : "text-[#8e8e93]"
            }
          >
            02 转曲文字还原
          </span>
          <span className="text-black/15">·</span>
          <span
            className={
              beatC > 0.35 ? "text-[#ff9500]" : "text-[#8e8e93]"
            }
          >
            03 安全清理与取色
          </span>
        </div>
      </div>

      {/* ── BEAT 3A: Illustrator L0 -> L3 Three-Level Autosave Evidence ── */}
      {beatA > 0.01 && (
        <div
          className="absolute inset-0 flex flex-col items-center justify-center px-12"
          style={{
            opacity: beatA,
            transform: `translate3d(0, ${(1 - beatA) * 28}px, 0) scale(${
              0.96 + beatA * 0.04
            })`,
          }}
        >
          <div className="mb-10 text-center">
            <h2
              className={`font-semibold tracking-[-0.03em] text-[#1d1d1f] ${
                isPortrait ? "text-[60px]" : "text-[62px]"
              }`}
            >
              每一次保存，都有
              <span className="text-[#248a3d]">三级证据</span>
            </h2>
            <p className="mt-2.5 text-[23px] text-[#636366]">
              Illustrator 原生守护 · 告别「以为保存了」的假象
            </p>
          </div>

          <div
            className="lg-window w-full rounded-[32px] p-9"
            style={{ maxWidth: isPortrait ? 920 : 1220 }}
          >
            <div className="flex flex-wrap items-center justify-between gap-4 border-b border-black/[0.06] pb-6">
              <div className="flex items-center gap-4">
                <div className="flex h-16 w-16 items-center justify-center rounded-[18px] bg-[#ff9500]/15 text-[26px] font-bold text-[#c95b00]">
                  Ai
                </div>
                <div>
                  <p className="text-[26px] font-semibold text-[#1d1d1f]">
                    品牌主视觉_最终版_v4.ai
                  </p>
                  <p className="font-mono text-[16px] text-[#8e8e93]">
                    ~/Projects/Brand2026/Master · 15s 原生心跳热同步
                  </p>
                </div>
              </div>

              {t >= 15.45 && (
                <div
                  className="inline-flex items-center gap-2.5 rounded-full bg-[#248a3d] px-5 py-2.5 text-[19px] font-semibold text-white shadow-[0_14px_30px_-8px_rgba(36,138,61,0.55)]"
                  style={{
                    transform: `scale(${springOut(prog(t, 15.45, 16.0))})`,
                  }}
                >
                  <ShieldCheck className="h-6 w-6" />
                  <span>L3 落盘已核验</span>
                </div>
              )}
            </div>

            <div
              className={`mt-8 grid gap-5 ${
                isPortrait ? "grid-cols-2" : "grid-cols-4"
              }`}
            >
              {EVIDENCE_STEPS.map((st) => {
                const active = easeOutBack(prog(t, st.at, st.at + 0.42), 1.4);
                const lit = active > 0.2;
                return (
                  <div
                    key={st.code}
                    className="rounded-[22px] border p-5 transition-colors"
                    style={{
                      background: lit
                        ? st.code === "L3"
                          ? "linear-gradient(155deg, rgba(52,199,89,0.16), rgba(36,138,61,0.08))"
                          : "rgba(0, 122, 255, 0.08)"
                        : "rgba(15, 23, 42, 0.03)",
                      borderColor: lit
                        ? st.code === "L3"
                          ? "rgba(36, 138, 61, 0.42)"
                          : "rgba(0, 122, 255, 0.3)"
                        : "rgba(15, 23, 42, 0.07)",
                      transform: `scale(${0.94 + active * 0.06})`,
                    }}
                  >
                    <div className="flex items-center justify-between">
                      <span
                        className="rounded-full px-3 py-1 font-mono text-[16px] font-bold"
                        style={{
                          background: lit
                            ? st.code === "L3"
                              ? "#248a3d"
                              : "#007aff"
                            : "rgba(15,23,42,0.08)",
                          color: lit ? "#fff" : "#8e8e93",
                        }}
                      >
                        {st.code}
                      </span>
                      <CheckCircle2
                        className="h-6 w-6"
                        style={{
                          opacity: active,
                          color: st.code === "L3" ? "#248a3d" : "#007aff",
                        }}
                      />
                    </div>
                    <p className="mt-5 text-[21px] font-semibold text-[#1d1d1f]">
                      {st.label}
                    </p>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      )}

      {/* ── BEAT 3B: Illustrator Outlined Vector -> Live Editable Text (THE HERO SHOT!) ── */}
      {beatB > 0.01 && (
        <div
          className="drafting-grid absolute inset-0 flex flex-col items-center justify-center px-12"
          style={{
            opacity: beatB,
            transform: `scale(${0.97 + beatB * 0.03})`,
          }}
        >
          <div className="mb-10 text-center">
            <h2
              className={`font-semibold tracking-[-0.03em] text-[#1d1d1f] ${
                isPortrait ? "text-[58px]" : "text-[62px]"
              }`}
            >
              文字转曲没备份？
              <span className="text-[#007aff]">一键离线还原</span>
            </h2>
            <p className="mt-2.5 text-[23px] text-[#636366]">
              Illustrator 2026 原生插件 · 离线 Vision 识字 + CoreText 字形匹配
            </p>
          </div>

          <div
            className="lg-window relative w-full overflow-hidden rounded-[34px] p-10"
            style={{ maxWidth: isPortrait ? 940 : 1320 }}
          >
            {/* Top Drafting Ruler Strip */}
            <div className="mb-8 flex items-center justify-between text-[16px] font-medium text-[#636366]">
              <span className="inline-flex items-center gap-2 font-mono">
                <ScanText className="h-5 w-5 text-[#007aff]" />
                CTTextRecovery.aip · arm64 Native
              </span>
              <span className="font-mono text-[#007aff]">
                {scanP < 0.98
                  ? `矢量路径扫描中 ${Math.round(scanP * 100)}%`
                  : "已还原为可编辑 AITextFrame"}
              </span>
            </div>

            {/* Dual-Layer Vector Outline vs Live Editable Text Split Stage */}
            <div className="relative flex h-[270px] w-full items-center justify-center overflow-hidden rounded-[24px] border border-[#007aff]/20 bg-white/85">
              {/* Layer 1 (Right of scanline): Dead Outlined Vector Paths with Anchor Points */}
              <div
                className="absolute inset-0 flex items-center justify-center"
                style={{
                  clipPath: `inset(0 0 0 ${scanP * 100}%)`,
                }}
              >
                <svg
                  viewBox="0 0 900 220"
                  className="h-full w-full max-w-[880px]"
                >
                  <text
                    x="450"
                    y="142"
                    textAnchor="middle"
                    fontSize={isPortrait ? "92" : "108"}
                    fontWeight="800"
                    fill="rgba(0, 122, 255, 0.05)"
                    stroke="#007aff"
                    strokeWidth="2.4"
                    strokeDasharray="6 4"
                    letterSpacing="8"
                  >
                    设计不止于形
                  </text>
                  {/* Bezier anchor control handles */}
                  {[128, 224, 342, 450, 560, 672, 768].map((cx, i) => (
                    <g key={cx}>
                      <line
                        x1={cx - 26}
                        y1={i % 2 === 0 ? 64 : 158}
                        x2={cx + 26}
                        y2={i % 2 === 0 ? 64 : 158}
                        stroke="#30b0c7"
                        strokeWidth="1.5"
                      />
                      <circle
                        cx={cx - 26}
                        cy={i % 2 === 0 ? 64 : 158}
                        r="4"
                        fill="#30b0c7"
                      />
                      <circle
                        cx={cx + 26}
                        cy={i % 2 === 0 ? 64 : 158}
                        r="4"
                        fill="#30b0c7"
                      />
                      <rect
                        x={cx - 5}
                        y={(i % 2 === 0 ? 64 : 158) - 5}
                        width="10"
                        height="10"
                        fill="#ffffff"
                        stroke="#007aff"
                        strokeWidth="2.2"
                      />
                    </g>
                  ))}
                </svg>
              </div>

              {/* Layer 2 (Left of scanline): Pixel-locked Live Editable Typography + Blinking Caret */}
              <div
                className="absolute inset-0 flex items-center justify-center bg-gradient-to-r from-[#007aff]/[0.045] to-transparent"
                style={{
                  clipPath: `inset(0 ${(1 - scanP) * 100}% 0 0)`,
                }}
              >
                <svg
                  viewBox="0 0 900 220"
                  className="h-full w-full max-w-[880px]"
                >
                  <text
                    x="450"
                    y="142"
                    textAnchor="middle"
                    fontSize={isPortrait ? "92" : "108"}
                    fontWeight="800"
                    fill="#1d1d1f"
                    letterSpacing="8"
                  >
                    设计不止于形
                  </text>
                  {/* Selection baseline underline */}
                  <rect
                    x={isPortrait ? "132" : "88"}
                    y="164"
                    width={isPortrait ? "636" : "724"}
                    height="4"
                    rx="2"
                    fill="rgba(0, 122, 255, 0.72)"
                  />
                  {/* Blinking blue live text cursor */}
                  <rect
                    x={isPortrait ? "784" : "826"}
                    y={isPortrait ? "56" : "44"}
                    width="6"
                    height={isPortrait ? "106" : "120"}
                    rx="3"
                    fill="#007aff"
                    opacity={Math.sin(t * 9) > -0.15 ? 1 : 0.15}
                  />
                </svg>
              </div>

              {/* Optical Blue Scanline Beam */}
              {scanP > 0.01 && scanP < 0.99 && (
                <div
                  className="pointer-events-none absolute top-0 bottom-0 w-[6px]"
                  style={{
                    left: `${scanP * 100}%`,
                    background:
                      "linear-gradient(180deg, rgba(0,122,255,0.2), #007aff 50%, rgba(0,122,255,0.2))",
                    boxShadow: "0 0 42px 14px rgba(0,122,255,0.55)",
                  }}
                />
              )}
            </div>

            {/* Bottom Match Evidence Pills */}
            <div
              className="mt-7 flex flex-wrap items-center justify-between gap-4"
              style={{
                opacity: Math.min(1, badgeMorphP * 1.4),
                transform: `translate3d(0, ${(1 - badgeMorphP) * 20}px, 0)`,
              }}
            >
              <div className="flex flex-wrap items-center gap-3">
                <span className="inline-flex items-center gap-2 rounded-full bg-[#007aff] px-5 py-2 text-[18px] font-semibold text-white">
                  <span>匹配字体：思源黑体 Bold</span>
                  <span className="rounded-full bg-white/20 px-2.5 py-0.5 font-mono text-[15px]">
                    96%
                  </span>
                </span>
                <span className="inline-flex items-center gap-2 rounded-full bg-[#248a3d]/12 px-4 py-2 text-[17px] font-semibold text-[#248a3d]">
                  <Layers className="h-5 w-5" />
                  <span>已保留隐藏备份层 CT_Outlines_Backup</span>
                </span>
              </div>
              <span className="font-mono text-[16px] text-[#636366]">
                原路径填色 RGB / CMYK 自动继承
              </span>
            </div>
          </div>
        </div>
      )}

      {/* ── BEAT 3C: Safe Storage Cleanup + CMYK Eyedropper Swatches ── */}
      {beatC > 0.01 && (
        <div
          className="absolute inset-0 flex flex-col items-center justify-center px-12"
          style={{
            opacity: beatC,
            transform: `translate3d(0, ${(1 - beatC) * 26}px, 0)`,
          }}
        >
          <div className="mb-10 text-center">
            <h2
              className={`font-semibold tracking-[-0.03em] text-[#1d1d1f] ${
                isPortrait ? "text-[58px]" : "text-[62px]"
              }`}
            >
              安全释放空间 · <span className="text-[#ff9500]">印前效率百宝箱</span>
            </h2>
            <p className="mt-2.5 text-[23px] text-[#636366]">
              白名单预演清理（仅移入废纸篓可还原）+ 原生取色 CMYK 换算
            </p>
          </div>

          <div
            className={`grid w-full gap-7 ${
              isPortrait ? "max-w-[940px] grid-cols-1" : "max-w-[1400px] grid-cols-12"
            }`}
          >
            {/* Left: Segmented Storage Cleanup Card */}
            <div
              className={`lg-window rounded-[30px] p-8 ${
                isPortrait ? "" : "col-span-7"
              }`}
            >
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-3.5">
                  <div className="flex h-13 w-13 items-center justify-center rounded-[16px] bg-[#30b0c7]/15 text-[#1b8ea3]">
                    <HardDrive className="h-7 w-7" />
                  </div>
                  <div>
                    <p className="text-[24px] font-semibold text-[#1d1d1f]">
                      安全储存清理
                    </p>
                    <p className="text-[16px] text-[#636366]">
                      Adobe 媒体缓存 · Figma · 剪映 · 大文件
                    </p>
                  </div>
                </div>
                <div className="inline-flex items-center gap-2 rounded-full bg-[#248a3d]/12 px-4 py-2 text-[16px] font-semibold text-[#248a3d]">
                  <Trash2 className="h-5 w-5" />
                  <span>仅移入废纸篓 · 可还原</span>
                </div>
              </div>

              {/* Animated Reclaim Counter */}
              <div className="mt-7 flex items-baseline justify-between">
                <span className="text-[18px] text-[#636366]">
                  {cleanP < 0.85 ? "正在安全移入废纸篓…" : "已安全释放空间"}
                </span>
                <span className="tabular-nums text-[46px] font-bold tracking-tight text-[#007aff]">
                  {lerp(0, 24.6, cleanP).toFixed(1)} GB
                </span>
              </div>

              {/* Watermelon Segmented Bar */}
              <div className="mt-4 flex h-6 w-full overflow-hidden rounded-full bg-black/[0.07]">
                <div
                  className="h-full bg-[#8e8e93]/45"
                  style={{ width: "44%" }}
                />
                <div
                  className="h-full bg-[#ff2d55]"
                  style={{ width: `${lerp(28, 3, cleanP)}%` }}
                />
                <div
                  className="h-full bg-[#ff9500]"
                  style={{ width: `${lerp(18, 2, cleanP)}%` }}
                />
              </div>

              <div className="mt-5 flex flex-wrap gap-5 text-[16px] text-[#636366]">
                <span className="inline-flex items-center gap-2">
                  <span className="h-3 w-3 rounded-full bg-[#ff2d55]" />
                  Adobe 媒体缓存 18.4 GB
                </span>
                <span className="inline-flex items-center gap-2">
                  <span className="h-3 w-3 rounded-full bg-[#ff9500]" />
                  开发与创意缓存 6.2 GB
                </span>
              </div>
            </div>

            {/* Right: Color Swatch Fan */}
            <div
              className={`lg-window rounded-[30px] p-8 ${
                isPortrait ? "" : "col-span-5"
              }`}
            >
              <div className="mb-6 flex items-center gap-3">
                <div className="flex h-12 w-12 items-center justify-center rounded-[15px] bg-[#ff2d55]/14 text-[#e01e4a]">
                  <Pipette className="h-6 w-6" />
                </div>
                <div>
                  <p className="text-[22px] font-semibold text-[#1d1d1f]">
                    屏幕取色 &amp; 印刷 CMYK
                  </p>
                  <p className="text-[15px] text-[#636366]">
                    一键复制 HEX / RGB / HSL / CMYK
                  </p>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3.5">
                {SWATCHES.map((sw, idx) => {
                  const p = easeOutCubic(
                    prog(t, 22.3 + idx * 0.14, 23.1 + idx * 0.14)
                  );
                  return (
                    <div
                      key={sw.hex}
                      className="lg-card rounded-[18px] p-4"
                      style={{
                        opacity: Math.min(1, p * 1.4),
                        transform: `translate3d(0, ${(1 - p) * 24}px, 0) scale(${
                          0.9 + swatchP * 0.1
                        })`,
                      }}
                    >
                      <div className="flex items-center gap-3">
                        <span
                          className="h-11 w-11 shrink-0 rounded-[12px] shadow-sm"
                          style={{ backgroundColor: sw.hex }}
                        />
                        <div className="min-w-0">
                          <p className="truncate text-[16px] font-semibold text-[#1d1d1f]">
                            {sw.name}
                          </p>
                          <p className="font-mono text-[14px] text-[#636366]">
                            {sw.hex}
                          </p>
                        </div>
                      </div>
                      <p className="mt-3 rounded-[8px] bg-black/[0.045] px-2.5 py-1.5 font-mono text-[12.5px] text-[#1d1d1f]">
                        {sw.cmyk}
                      </p>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
