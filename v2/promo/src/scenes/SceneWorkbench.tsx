import {
  Activity,
  BatteryCharging,
  Cpu,
  HardDrive,
  Layers,
  PenTool,
  ShieldCheck,
  Sparkles,
  Wrench,
  Zap,
} from "lucide-react";
import {
  type AspectMode,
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

const WEEKLY_BARS = [
  { day: "日", pct: 44, today: false },
  { day: "一", pct: 68, today: false },
  { day: "二", pct: 82, today: false },
  { day: "三", pct: 61, today: false },
  { day: "四", pct: 76, today: false },
  { day: "五", pct: 92, today: false },
  { day: "六", pct: 86, today: true },
];

export function SceneWorkbench({ t, aspect }: SceneProps) {
  const env = sceneEnvelope(t, 6.2, 13.0, 0.5, 0.55);
  if (env <= 0.001) return null;

  const isPortrait = aspect === "9:16";
  const heroP = easeOutExpo(prog(t, 6.4, 7.45));
  const winP = easeOutExpo(prog(t, 6.95, 8.35));
  const metricsP = easeOutCubic(prog(t, 7.6, 9.2));
  const hudP = springOut(prog(t, 9.45, 10.65));

  const cpuVal = Math.round(lerp(6, 24, metricsP));
  const memVal = Math.round(lerp(18, 48, metricsP));
  const diskAvail = Math.round(lerp(42, 168, metricsP));
  const battVal = Math.round(lerp(65, 96, metricsP));

  return (
    <div
      className="absolute inset-0 overflow-hidden"
      style={{
        opacity: env,
        background:
          "radial-gradient(640px 520px at 10% 10%, rgba(120,165,255,0.20), transparent 72%), radial-gradient(600px 520px at 90% 90%, rgba(196,170,255,0.18), transparent 72%), #f7f9fc",
      }}
    >
      <div
        className={`relative flex h-full w-full flex-col items-center justify-center ${
          isPortrait ? "px-10 pt-24 pb-20" : "px-16 pt-12 pb-10"
        }`}
      >
        {/* Top Kinetic Title */}
        <div
          className={`flex flex-col items-center text-center ${
            isPortrait ? "mb-12" : "mb-8"
          }`}
          style={{
            opacity: heroP,
            transform: `translate3d(0, ${(1 - heroP) * 32}px, 0)`,
          }}
        >
          <div className="lg-pill-light mb-4 inline-flex items-center gap-2.5 rounded-full px-5 py-2 text-[18px] font-medium text-[#0066d6]">
            <Zap className="h-5 w-5 fill-[#007aff] text-[#007aff]" />
            <span>Tauri 2 · Rust 10 Crate 微内核 · macOS &amp; Windows</span>
          </div>
          <h1
            className={`font-semibold tracking-[-0.035em] text-[#1d1d1f] ${
              isPortrait ? "text-[70px] leading-[1.12]" : "text-[68px] leading-[1.08]"
            }`}
          >
            创作工具箱{" "}
            <span className="bg-gradient-to-r from-[#007aff] to-[#5856d6] bg-clip-text text-transparent">
              v2
            </span>
          </h1>
          <p className="mt-3 text-[24px] text-[#636366]">
            原生液态玻璃工作台 · 硬件监测、创作时长与高频效率工具一屏掌控
          </p>
        </div>

        {/* 3D Perspective Liquid Glass Main Window */}
        <div
          className="relative w-full"
          style={{
            maxWidth: isPortrait ? 960 : 1480,
            perspective: "1800px",
          }}
        >
          <div
            className="lg-window relative overflow-hidden rounded-[32px]"
            style={{
              opacity: Math.min(1, winP * 1.4),
              transform: `rotateX(${lerp(16, 0, winP)}deg) translate3d(0, ${
                (1 - winP) * 70
              }px, 0) scale(${lerp(0.9, 1, winP)})`,
            }}
          >
            {/* Window Top Bar */}
            <div className="flex items-center justify-between border-b border-black/[0.06] bg-white/60 px-7 py-4">
              <div className="flex items-center gap-3">
                <span className="h-3.5 w-3.5 rounded-full bg-[#ff5f57]" />
                <span className="h-3.5 w-3.5 rounded-full bg-[#febc2e]" />
                <span className="h-3.5 w-3.5 rounded-full bg-[#28c840]" />
                <div className="ml-4 flex items-center gap-2.5">
                  <img
                    src="/app-icon.png"
                    alt=""
                    className="h-7 w-7 rounded-[8px]"
                  />
                  <span className="text-[19px] font-semibold text-[#1d1d1f]">
                    创作工具箱
                  </span>
                  <span className="rounded-full bg-[#007aff]/10 px-2.5 py-0.5 font-mono text-[13px] font-semibold text-[#0066d6]">
                    v2.0.0
                  </span>
                </div>
              </div>

              {/* Segmented Tabs */}
              <div className="flex items-center gap-1 rounded-full bg-black/[0.06] p-1 text-[16px] font-medium">
                <span className="rounded-full bg-white px-5 py-1.5 text-[#1d1d1f] shadow-xs">
                  设备概览
                </span>
                <span className="px-4 py-1.5 text-[#636366]">储存清理</span>
                <span className="px-4 py-1.5 text-[#636366]">系统维护</span>
              </div>
            </div>

            {/* Body Grid: Sidebar (16:9 only) + Main Dashboard */}
            <div className="flex">
              {!isPortrait && (
                <div className="w-[240px] shrink-0 border-r border-black/[0.06] bg-white/45 p-5">
                  <div className="space-y-2 text-[17px] font-medium">
                    {[
                      { icon: Activity, label: "工作台", active: true },
                      { icon: PenTool, label: "设计辅助", active: false },
                      { icon: Sparkles, label: "AI 效率", active: false },
                      { icon: Layers, label: "插件运行", active: false },
                      { icon: Wrench, label: "扩展与更新", active: false },
                    ].map((nav) => {
                      const Icon = nav.icon;
                      return (
                        <div
                          key={nav.label}
                          className={`flex items-center gap-3 rounded-[14px] px-4 py-3 ${
                            nav.active
                              ? "bg-[#007aff] text-white shadow-[0_8px_20px_-6px_rgba(0,122,255,0.55)]"
                              : "text-[#4a4a4e]"
                          }`}
                        >
                          <Icon className="h-5 w-5" />
                          <span>{nav.label}</span>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}

              {/* Dashboard Content */}
              <div className="flex-1 space-y-6 p-7">
                {/* 4 Telemetry Cards */}
                <div
                  className={`grid gap-5 ${
                    isPortrait ? "grid-cols-2" : "grid-cols-4"
                  }`}
                >
                  {[
                    {
                      label: "处理器 · Apple Silicon",
                      value: `${cpuVal}%`,
                      sub: "14 核 · 10P + 4E",
                      pct: cpuVal,
                      color: "#007aff",
                      icon: Cpu,
                    },
                    {
                      label: "统一内存 · 压力正常",
                      value: `${memVal}%`,
                      sub: "15.4 / 32.0 GB",
                      pct: memVal,
                      color: "#5856d6",
                      icon: Activity,
                    },
                    {
                      label: "储存空间 · 极速 SSD",
                      value: `${diskAvail} GB`,
                      sub: "可用 · 已清理 24.6 GB",
                      pct: 64,
                      color: "#30b0c7",
                      icon: HardDrive,
                    },
                    {
                      label: "电池健康 · 96W 快充",
                      value: `${battVal}%`,
                      sub: "循环 42 次 · 30.5°C",
                      pct: battVal,
                      color: "#248a3d",
                      icon: BatteryCharging,
                    },
                  ].map((item) => {
                    const Icon = item.icon;
                    return (
                      <div
                        key={item.label}
                        className="lg-card rounded-[22px] p-5"
                      >
                        <div className="flex items-center justify-between">
                          <span className="text-[15px] font-medium text-[#636366]">
                            {item.label}
                          </span>
                          <Icon
                            className="h-5 w-5"
                            style={{ color: item.color }}
                          />
                        </div>
                        <p className="tabular-nums mt-3 text-[34px] font-semibold tracking-tight text-[#1d1d1f]">
                          {item.value}
                        </p>
                        <div className="mt-3 h-2 w-full overflow-hidden rounded-full bg-black/[0.07]">
                          <div
                            className="h-full rounded-full"
                            style={{
                              width: `${item.pct}%`,
                              backgroundColor: item.color,
                            }}
                          />
                        </div>
                        <p className="tabular-nums mt-2.5 text-[14px] text-[#8e8e93]">
                          {item.sub}
                        </p>
                      </div>
                    );
                  })}
                </div>

                {/* Screen Time + Creative Focus Card */}
                <div
                  className={`lg-card flex justify-between gap-5 rounded-[24px] p-6 ${
                    isPortrait ? "flex-col items-stretch" : "flex-row items-end"
                  }`}
                >
                  <div className="space-y-2">
                    <div className="inline-flex items-center gap-2 rounded-full bg-[#248a3d]/10 px-3.5 py-1 text-[14px] font-semibold text-[#248a3d]">
                      <ShieldCheck className="h-4 w-4" />
                      <span>护眼休息守护 · 已连续专注 38 / 45 分钟</span>
                    </div>
                    <p className="text-[16px] text-[#636366]">今日深度创作时长</p>
                    <p className="tabular-nums text-[44px] leading-none font-semibold tracking-tight text-[#1d1d1f]">
                      5 小时 42 分钟
                    </p>
                    <div className="flex items-center gap-5 pt-2 text-[15px] text-[#636366]">
                      <span className="inline-flex items-center gap-2">
                        <span className="h-2.5 w-2.5 rounded-full bg-[#007aff]" />
                        设计 3h 20m
                      </span>
                      <span className="inline-flex items-center gap-2">
                        <span className="h-2.5 w-2.5 rounded-full bg-[#ff9500]" />
                        音视频 1h 18m
                      </span>
                      <span className="inline-flex items-center gap-2">
                        <span className="h-2.5 w-2.5 rounded-full bg-[#30b0c7]" />
                        AI 协作 1h 04m
                      </span>
                    </div>
                  </div>

                  {/* Animated 7-day bars */}
                  <div className="flex h-[132px] w-full max-w-[420px] items-end gap-3.5">
                    {WEEKLY_BARS.map((bar, idx) => {
                      const barP = easeOutExpo(
                        prog(t, 7.85 + idx * 0.08, 8.95 + idx * 0.08)
                      );
                      return (
                        <div
                          key={bar.day}
                          className="flex h-full flex-1 flex-col items-center justify-end gap-2"
                        >
                          <div
                            className="w-full rounded-t-[10px]"
                            style={{
                              height: `${Math.max(8, bar.pct * barP)}%`,
                              background: bar.today
                                ? "linear-gradient(180deg, #007aff 0%, #5856d6 100%)"
                                : "rgba(15, 23, 42, 0.14)",
                            }}
                          />
                          <span
                            className={`text-[14px] font-medium ${
                              bar.today ? "text-[#007aff]" : "text-[#8e8e93]"
                            }`}
                          >
                            {bar.day}
                          </span>
                        </div>
                      );
                    })}
                  </div>
                </div>
              </div>
            </div>
          </div>

          {/* Floating Desktop Telemetry HUD Pop-out (Dynamic Island style) */}
          <div
            className="lg-dark-glass absolute flex items-center gap-5 rounded-[24px] px-6 py-4 text-white"
            style={{
              right: isPortrait ? 18 : -28,
              bottom: isPortrait ? -56 : -26,
              opacity: Math.min(1, hudP * 1.4),
              transform: `translate3d(${(1 - hudP) * 90}px, ${(1 - hudP) * 28}px, 0) scale(${
                0.86 + hudP * 0.14
              })`,
            }}
          >
            <div className="flex items-center gap-2.5">
              <span className="h-3 w-3 rounded-full bg-[#30d158] shadow-[0_0_12px_#30d158]" />
              <span className="text-[16px] font-semibold">桌面悬浮 HUD</span>
            </div>
            <span className="h-5 w-px bg-white/15" />
            <div className="tabular-nums flex items-center gap-4 font-mono text-[16px]">
              <span>
                CPU <strong className="text-[#64d2ff]">{cpuVal}%</strong>
              </span>
              <span>
                MEM <strong className="text-[#bf5af2]">{memVal}%</strong>
              </span>
              <span>
                ↓ <strong className="text-[#30d158]">42.8 MB/s</strong>
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
