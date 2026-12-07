import {
  AlertTriangle,
  BatteryWarning,
  FileWarning,
  HardDrive,
  Type,
} from "lucide-react";
import {
  type AspectMode,
  easeInOutCubic,
  easeOutBack,
  easeOutCubic,
  easeOutExpo,
  lerp,
  prog,
  sceneEnvelope,
  springOut,
} from "../engine/timeline";

interface SceneProps {
  t: number;
  aspect: AspectMode;
}

interface ChaosAlert {
  id: string;
  icon: typeof AlertTriangle;
  tone: string;
  bg: string;
  title: string;
  detail: string;
  enterAt: number;
  x16: number;
  y16: number;
  x9: number;
  y9: number;
  rot: number;
}

const ALERTS: ChaosAlert[] = [
  {
    id: "ai-crash",
    icon: AlertTriangle,
    tone: "#ff453a",
    bg: "rgba(255, 69, 58, 0.16)",
    title: "Adobe Illustrator 意外退出",
    detail: "未保存的《品牌主视觉_v4.ai》已丢失 42 分钟进度",
    enterAt: 0.35,
    x16: -430,
    y16: -215,
    x9: -140,
    y9: -420,
    rot: -4.2,
  },
  {
    id: "disk-full",
    icon: HardDrive,
    tone: "#ff9f0a",
    bg: "rgba(255, 159, 10, 0.16)",
    title: "启动磁盘几乎已满 · 96%",
    detail: "媒体与渲染缓存占用 48.2 GB，导出任务已中止",
    enterAt: 0.78,
    x16: 410,
    y16: -190,
    x9: 155,
    y9: -200,
    rot: 3.8,
  },
  {
    id: "font-missing",
    icon: Type,
    tone: "#bf5af2",
    bg: "rgba(191, 90, 242, 0.16)",
    title: "转曲文字无法修改 · 字体缺失",
    detail: "源稿未备份，客户临时要求修改主标题文案",
    enterAt: 1.22,
    x16: -460,
    y16: 130,
    x9: -155,
    y9: 20,
    rot: 2.9,
  },
  {
    id: "sleep-abort",
    icon: BatteryWarning,
    tone: "#ff9f0a",
    bg: "rgba(255, 159, 10, 0.16)",
    title: "渲染导出已中断",
    detail: "系统自动进入睡眠，120 张 4K 素材需重新导出",
    enterAt: 1.65,
    x16: 435,
    y16: 165,
    x9: 145,
    y9: 240,
    rot: -3.4,
  },
  {
    id: "clip-lost",
    icon: FileWarning,
    tone: "#64d2ff",
    bg: "rgba(100, 210, 255, 0.16)",
    title: "14 个零散小工具来回切换",
    detail: "色值、OCR、转图、压缩、AI 对话散落各处",
    enterAt: 2.08,
    x16: 10,
    y16: 260,
    x9: -25,
    y9: 455,
    rot: 1.6,
  },
];

export function SceneChaos({ t, aspect }: SceneProps) {
  const env = sceneEnvelope(t, 0.0, 6.2, 0.1, 0.55);
  if (env <= 0.001) return null;

  const isPortrait = aspect === "9:16";
  // Laser beam sweeps left-to-right at 3.55s -> 4.35s
  const beamP = easeInOutCubic(prog(t, 3.55, 4.35));
  const beamVisible = t >= 3.5 && t <= 4.55;
  const implodeP = easeInOutCubic(prog(t, 3.65, 4.65));

  // Center App Icon emerges as chaos implodes (4.2s -> 5.4s)
  const iconP = springOut(prog(t, 4.2, 5.25));
  // Radiant white/blue luminance iris bloom right before Scene 2 (5.55s -> 6.3s)
  const bloomP = easeInOutCubic(prog(t, 5.55, 6.35));

  // Headline 1 (chaos): 0.25s -> 3.65s
  const h1In = easeOutExpo(prog(t, 0.25, 1.05));
  const h1Out = 1 - easeOutCubic(prog(t, 3.45, 3.95));

  // Headline 2 (calm): 4.55s -> 6.05s
  const h2In = easeOutExpo(prog(t, 4.55, 5.35));

  return (
    <div
      className="absolute inset-0 overflow-hidden"
      style={{
        opacity: env,
        background:
          "radial-gradient(ellipse 80% 65% at 50% 45%, #121728 0%, #070910 68%, #040508 100%)",
      }}
    >
      {/* Subtle red tension ambient glow fading out on implode */}
      <div
        className="pointer-events-none absolute inset-0"
        style={{
          opacity: (1 - implodeP) * 0.65,
          background:
            "radial-gradient(circle 540px at 26% 32%, rgba(255,59,48,0.16), transparent 70%), radial-gradient(circle 520px at 74% 68%, rgba(255,149,0,0.14), transparent 70%)",
        }}
      />

      {/* Cobalt calm ambient halo growing with App Icon */}
      <div
        className="pointer-events-none absolute inset-0"
        style={{
          opacity: iconP * 0.9,
          background:
            "radial-gradient(circle 480px at 50% 48%, rgba(0,122,255,0.34), rgba(88,86,214,0.12) 48%, transparent 74%)",
        }}
      />

      {/* Floating Chaos Alert Cards */}
      <div className="absolute inset-0 flex items-center justify-center">
        {ALERTS.map((card) => {
          const enter = easeOutBack(prog(t, card.enterAt, card.enterAt + 0.52), 1.35);
          if (enter <= 0.001) return null;
          const baseX = isPortrait ? card.x9 : card.x16;
          const baseY = isPortrait ? card.y9 : card.y16;
          const x = lerp(baseX, 0, implodeP);
          const y = lerp(baseY + (1 - enter) * 48, 0, implodeP);
          const rot = lerp(card.rot, card.rot * 3.8, implodeP);
          const scale = lerp(0.82 + enter * 0.18, 0.12, implodeP);
          const opacity = Math.min(1, enter * 1.4) * (1 - prog(t, 4.15, 4.55));
          const Icon = card.icon;

          return (
            <div
              key={card.id}
              className="lg-dark-glass absolute flex items-center gap-4 rounded-[24px] px-6 py-5"
              style={{
                width: isPortrait ? 560 : 470,
                opacity,
                transform: `translate3d(${x}px, ${y}px, 0) rotate(${rot}deg) scale(${scale})`,
                borderColor: "rgba(255,255,255,0.14)",
              }}
            >
              <div
                className="flex h-13 w-13 shrink-0 items-center justify-center rounded-[16px]"
                style={{ backgroundColor: card.bg, color: card.tone }}
              >
                <Icon className="h-7 w-7" strokeWidth={2.1} />
              </div>
              <div className="min-w-0 flex-1">
                <p className="truncate text-[21px] font-semibold tracking-tight text-white">
                  {card.title}
                </p>
                <p className="mt-1 truncate text-[15px] text-slate-300/85">
                  {card.detail}
                </p>
              </div>
            </div>
          );
        })}
      </div>

      {/* Center Kinetic Headline 1 (Chaos) */}
      <div
        className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center px-16 text-center"
        style={{
          opacity: h1In * h1Out,
          transform: `translate3d(0, ${(1 - h1In) * 34}px, 0) scale(${0.96 + h1In * 0.04})`,
        }}
      >
        <span className="mb-4 rounded-full border border-white/15 bg-white/8 px-5 py-1.5 text-[18px] font-medium tracking-wide text-slate-200">
          设计师与创作者的日常痛点
        </span>
        <h1
          className={`font-semibold tracking-[-0.03em] text-white drop-shadow-[0_12px_36px_rgba(0,0,0,0.65)] ${
            isPortrait ? "text-[66px] leading-[1.18]" : "text-[76px] leading-[1.14]"
          }`}
        >
          你的创作，不该被
          <br />
          <span className="bg-gradient-to-r from-[#ff6961] via-[#ff9f0a] to-[#ffd60a] bg-clip-text text-transparent">
            十几个零散工具
          </span>
          打断
        </h1>
      </div>

      {/* Cobalt Specular Optical Laser Sweep */}
      {beamVisible && (
        <div
          className="pointer-events-none absolute top-0 bottom-0"
          style={{
            left: `${lerp(-12, 112, beamP)}%`,
            width: 140,
            transform: "translateX(-50%)",
            opacity: Math.sin(beamP * Math.PI),
            background:
              "linear-gradient(90deg, transparent 0%, rgba(0,122,255,0.45) 42%, rgba(160,220,255,0.98) 50%, rgba(0,122,255,0.45) 58%, transparent 100%)",
            boxShadow: "0 0 90px 28px rgba(0,122,255,0.6)",
          }}
        />
      )}

      {/* Converged Creative Toolbox v2 Liquid Glass App Icon + Calm Headline */}
      {t >= 4.15 && (
        <div className="absolute inset-0 flex flex-col items-center justify-center px-12 text-center">
          <div
            className="relative flex items-center justify-center"
            style={{
              opacity: Math.min(1, iconP * 1.4),
              transform: `scale(${0.45 + iconP * 0.55})`,
            }}
          >
            {/* Concentric glass specular rings */}
            <div
              className="absolute rounded-[56px] border border-[#5ac8fa]/35"
              style={{
                width: 248,
                height: 248,
                transform: `scale(${0.92 + Math.sin(t * 3.5) * 0.04})`,
                boxShadow: "0 0 80px rgba(0, 122, 255, 0.35)",
              }}
            />
            <div
              className="flex h-[188px] w-[188px] items-center justify-center rounded-[44px] p-4"
              style={{
                background:
                  "linear-gradient(145deg, rgba(255,255,255,0.22) 0%, rgba(255,255,255,0.06) 100%)",
                border: "1.5px solid rgba(255,255,255,0.38)",
                boxShadow:
                  "inset 0 2px 0 rgba(255,255,255,0.55), 0 32px 80px rgba(0,122,255,0.48)",
                backdropFilter: "blur(24px)",
              }}
            >
              <img
                src="/app-icon.png"
                alt="Creative Toolbox v2"
                className="h-full w-full rounded-[32px] object-contain drop-shadow-[0_12px_24px_rgba(0,0,0,0.45)]"
              />
            </div>
          </div>

          <div
            className="mt-10"
            style={{
              opacity: h2In,
              transform: `translate3d(0, ${(1 - h2In) * 28}px, 0)`,
            }}
          >
            <p className="text-[22px] font-medium tracking-[0.18em] text-[#64d2ff] uppercase">
              ALL IN ONE WORKSPACE
            </p>
            <h2
              className={`mt-3 font-semibold tracking-[-0.03em] text-white ${
                isPortrait ? "text-[62px]" : "text-[68px]"
              }`}
            >
              一切，归于一处
            </h2>
          </div>
        </div>
      )}

      {/* Luminous Iris Bloom into Scene 2 Liquid Glass */}
      {bloomP > 0 && (
        <div
          className="pointer-events-none absolute inset-0"
          style={{
            opacity: bloomP,
            background: `radial-gradient(circle ${lerp(
              160,
              2200,
              bloomP
            )}px at 50% 48%, #fbfbfd 0%, #eff5ff 55%, rgba(235,244,255,0.85) 100%)`,
          }}
        />
      )}
    </div>
  );
}
