import {
  Camera,
  EyeOff,
  Film,
  Maximize2,
  Monitor,
  Pause,
  Play,
  Repeat,
  RotateCcw,
  Smartphone,
  Square,
  Volume2,
  VolumeX,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { PromoSoundEngine } from "./engine/soundEngine";
import {
  type AspectMode,
  SCENES,
  TOTAL_DURATION,
  activeSceneAt,
  formatTimecode,
} from "./engine/timeline";
import { SceneAiAndBatch } from "./scenes/SceneAiAndBatch";
import { SceneChaos } from "./scenes/SceneChaos";
import { SceneDesignMagic } from "./scenes/SceneDesignMagic";
import { SceneFinale } from "./scenes/SceneFinale";
import { SceneOpenSource } from "./scenes/SceneOpenSource";
import { SceneWorkbench } from "./scenes/SceneWorkbench";

type ExtendedDisplayMediaOptions = DisplayMediaStreamOptions & {
  preferCurrentTab?: boolean;
};

function readInitialParams(): {
  initialTime: number;
  initialAspect: AspectMode;
  initialClean: boolean;
  initialPlaying: boolean;
} {
  if (typeof window === "undefined") {
    return {
      initialTime: 0,
      initialAspect: "16:9",
      initialClean: false,
      initialPlaying: true,
    };
  }
  const params = new URLSearchParams(window.location.search);
  const tRaw = Number(params.get("t"));
  const initialTime =
    Number.isFinite(tRaw) && tRaw >= 0 && tRaw <= TOTAL_DURATION ? tRaw : 0;
  const aspectRaw = params.get("aspect");
  const initialAspect: AspectMode = aspectRaw === "9:16" ? "9:16" : "16:9";
  const initialClean = params.get("clean") === "1";
  const initialPlaying = params.get("paused") !== "1";
  return { initialTime, initialAspect, initialClean, initialPlaying };
}

export function App() {
  const initial = useMemo(readInitialParams, []);

  const [time, setTime] = useState<number>(initial.initialTime);
  const [playing, setPlaying] = useState<boolean>(initial.initialPlaying);
  const [aspect, setAspect] = useState<AspectMode>(initial.initialAspect);
  const [speed, setSpeed] = useState<number>(1);
  const [loop, setLoop] = useState<boolean>(true);
  const [muted, setMuted] = useState<boolean>(true);
  const [cleanMode, setCleanMode] = useState<boolean>(initial.initialClean);
  const [cleanHintVisible, setCleanHintVisible] = useState<boolean>(false);
  const [recording, setRecording] = useState<boolean>(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const stageHostRef = useRef<HTMLDivElement | null>(null);
  const [scale, setScale] = useState<number>(0.5);

  const timeRef = useRef<number>(initial.initialTime);
  const playingRef = useRef<boolean>(initial.initialPlaying);
  const speedRef = useRef<number>(1);
  const loopRef = useRef<boolean>(true);
  const recordingRef = useRef<boolean>(false);

  const soundRef = useRef<PromoSoundEngine | null>(null);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const chunksRef = useRef<Blob[]>([]);

  if (!soundRef.current) {
    soundRef.current = new PromoSoundEngine();
    soundRef.current.setMuted(true);
  }

  useEffect(() => {
    playingRef.current = playing;
  }, [playing]);

  useEffect(() => {
    speedRef.current = speed;
  }, [speed]);

  useEffect(() => {
    loopRef.current = loop;
  }, [loop]);

  useEffect(() => {
    recordingRef.current = recording;
  }, [recording]);

  const stageW = aspect === "16:9" ? 1920 : 1080;
  const stageH = aspect === "16:9" ? 1080 : 1920;

  // Responsive lossless canvas scaling via ResizeObserver
  useEffect(() => {
    const host = stageHostRef.current;
    if (!host) return;
    const updateScale = () => {
      const rect = host.getBoundingClientRect();
      const pad = cleanMode ? 0 : 28;
      const availW = Math.max(120, rect.width - pad * 2);
      const availH = Math.max(120, rect.height - pad * 2);
      setScale(Math.min(availW / stageW, availH / stageH));
    };
    updateScale();
    const ro = new ResizeObserver(updateScale);
    ro.observe(host);
    return () => ro.disconnect();
  }, [stageW, stageH, cleanMode]);

  const stopRecording = useCallback(() => {
    const rec = recorderRef.current;
    if (rec && rec.state !== "inactive") {
      rec.stop();
    }
    streamRef.current?.getTracks().forEach((tr) => tr.stop());
    streamRef.current = null;
    setRecording(false);
    recordingRef.current = false;
  }, []);

  // Deterministic requestAnimationFrame playback loop
  useEffect(() => {
    let rafId = 0;
    let lastTs: number | null = null;

    const tick = (ts: number) => {
      if (lastTs !== null && playingRef.current) {
        const dt = Math.min(0.05, Math.max(0, (ts - lastTs) / 1000)) * speedRef.current;
        const prevT = timeRef.current;
        let nextT = prevT + dt;

        if (nextT >= TOTAL_DURATION) {
          if (recordingRef.current) {
            nextT = TOTAL_DURATION;
            timeRef.current = nextT;
            setTime(nextT);
            setPlaying(false);
            playingRef.current = false;
            window.setTimeout(() => stopRecording(), 260);
          } else if (loopRef.current) {
            nextT = 0;
            timeRef.current = 0;
            setTime(0);
          } else {
            nextT = TOTAL_DURATION;
            timeRef.current = TOTAL_DURATION;
            setTime(TOTAL_DURATION);
            setPlaying(false);
            playingRef.current = false;
          }
        } else {
          soundRef.current?.triggerWindow(prevT, nextT);
          timeRef.current = nextT;
          setTime(nextT);
        }
      }
      lastTs = ts;
      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [stopRecording]);

  const showTempStatus = useCallback((msg: string) => {
    setStatusMessage(msg);
    window.setTimeout(() => {
      setStatusMessage((curr) => (curr === msg ? null : curr));
    }, 3400);
  }, []);

  const seekTo = useCallback((target: number) => {
    const clamped = Math.max(0, Math.min(TOTAL_DURATION, target));
    timeRef.current = clamped;
    setTime(clamped);
  }, []);

  const togglePlay = useCallback(() => {
    soundRef.current?.unlock();
    if (timeRef.current >= TOTAL_DURATION - 0.05) {
      timeRef.current = 0;
      setTime(0);
    }
    setPlaying((p) => !p);
  }, []);

  const restartFilm = useCallback(() => {
    soundRef.current?.unlock();
    timeRef.current = 0;
    setTime(0);
    setPlaying(true);
  }, []);

  const toggleMute = useCallback(() => {
    soundRef.current?.unlock();
    setMuted((prev) => {
      const next = !prev;
      soundRef.current?.setMuted(next);
      return next;
    });
  }, []);

  const enterCleanMode = useCallback((autoReplay: boolean) => {
    soundRef.current?.unlock();
    setCleanMode(true);
    setCleanHintVisible(true);
    window.setTimeout(() => setCleanHintVisible(false), 2400);
    if (autoReplay) {
      timeRef.current = 0;
      setTime(0);
      setPlaying(true);
    }
  }, []);

  const startWebmRecording = useCallback(async () => {
    if (recordingRef.current) {
      stopRecording();
      return;
    }
    if (
      typeof navigator === "undefined" ||
      !navigator.mediaDevices?.getDisplayMedia ||
      typeof MediaRecorder === "undefined"
    ) {
      showTempStatus("当前浏览器不支持标签页直录，请按 H 进入纯净模式配合 QuickTime / CleanShot 录屏");
      return;
    }

    try {
      const options: ExtendedDisplayMediaOptions = {
        video: { frameRate: 60 },
        audio: false,
        preferCurrentTab: true,
      };
      const stream = await navigator.mediaDevices.getDisplayMedia(options);
      streamRef.current = stream;
      chunksRef.current = [];

      const mimeType = MediaRecorder.isTypeSupported("video/webm;codecs=vp9")
        ? "video/webm;codecs=vp9"
        : "video/webm";
      const recorder = new MediaRecorder(stream, {
        mimeType,
        videoBitsPerSecond: 12_000_000,
      });
      recorderRef.current = recorder;

      recorder.ondataavailable = (ev) => {
        if (ev.data && ev.data.size > 0) {
          chunksRef.current.push(ev.data);
        }
      };

      recorder.onstop = () => {
        const blob = new Blob(chunksRef.current, { type: mimeType });
        if (blob.size > 0) {
          const url = URL.createObjectURL(blob);
          const a = document.createElement("a");
          a.href = url;
          a.download = `creative-toolbox-v2-promo-${aspect === "16:9" ? "16x9" : "9x16"}.webm`;
          a.click();
          window.setTimeout(() => URL.revokeObjectURL(url), 4000);
          showTempStatus("已导出 .webm 宣传片成片，可直接上传或转码 MP4");
        }
        setCleanMode(false);
      };

      stream.getVideoTracks()[0]?.addEventListener("ended", () => {
        stopRecording();
      });

      soundRef.current?.unlock();
      setCleanMode(true);
      setCleanHintVisible(false);
      setRecording(true);
      recordingRef.current = true;
      timeRef.current = 0;
      setTime(0);
      setPlaying(true);
      playingRef.current = true;
      recorder.start(200);
    } catch {
      showTempStatus("已取消录制 · 也可按 H 键进入纯净录制模式使用系统录屏");
    }
  }, [aspect, showTempStatus, stopRecording]);

  // Global keyboard shortcuts for director workflow
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement) return;
      if (e.code === "Space") {
        e.preventDefault();
        togglePlay();
      } else if (e.key === "r" || e.key === "R") {
        e.preventDefault();
        restartFilm();
      } else if (e.key === "h" || e.key === "H") {
        e.preventDefault();
        if (cleanMode) {
          setCleanMode(false);
        } else {
          enterCleanMode(false);
        }
      } else if (e.key === "Escape") {
        if (recordingRef.current) {
          stopRecording();
        }
        setCleanMode(false);
      } else if (e.key === "m" || e.key === "M") {
        toggleMute();
      } else if (e.key >= "1" && e.key <= "6") {
        const idx = Number(e.key) - 1;
        const targetScene = SCENES[idx];
        if (targetScene) {
          seekTo(targetScene.start + 0.05);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [cleanMode, enterCleanMode, restartFilm, seekTo, stopRecording, toggleMute, togglePlay]);

  const currentScene = activeSceneAt(time);
  const progressPct = (time / TOTAL_DURATION) * 100;

  return (
    <div
      className={`relative flex h-screen w-screen flex-col overflow-hidden select-none ${
        cleanMode ? "bg-black" : "bg-[#0d111a]"
      }`}
    >
      {/* Top Director Header Bar (Hidden in Clean Recording Mode) */}
      {!cleanMode && (
        <header className="z-30 flex h-14 shrink-0 items-center justify-between border-b border-white/10 bg-[#121724]/92 px-5 text-white backdrop-blur-xl">
          <div className="flex items-center gap-3">
            <img
              src="/app-icon.png"
              alt="App Icon"
              className="h-7 w-7 rounded-[7px] shadow-sm"
            />
            <div className="flex items-baseline gap-2.5">
              <span className="text-[14.5px] font-semibold tracking-tight">
                创作工具箱 v2 · 宣传片代码导演台
              </span>
              <span className="hidden rounded-full bg-white/10 px-2.5 py-0.5 font-mono text-[11px] text-white/70 sm:inline">
                {stageW}×{stageH} · 60fps
              </span>
            </div>
          </div>

          <div className="flex items-center gap-2">
            {/* Aspect Ratio Switch */}
            <div className="flex items-center rounded-full border border-white/12 bg-white/[0.06] p-0.5 text-[12px]">
              <button
                type="button"
                onClick={() => setAspect("16:9")}
                className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 font-medium transition ${
                  aspect === "16:9"
                    ? "bg-[#007aff] text-white shadow-sm"
                    : "text-white/65 hover:text-white"
                }`}
              >
                <Monitor className="h-3.5 w-3.5" />
                16:9 横屏
              </button>
              <button
                type="button"
                onClick={() => setAspect("9:16")}
                className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 font-medium transition ${
                  aspect === "9:16"
                    ? "bg-[#007aff] text-white shadow-sm"
                    : "text-white/65 hover:text-white"
                }`}
              >
                <Smartphone className="h-3.5 w-3.5" />
                9:16 竖屏
              </button>
            </div>

            {/* Clean Recording Mode (from 00:00) */}
            <button
              type="button"
              onClick={() => enterCleanMode(true)}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/[0.08] px-3.5 py-1.5 text-[12.5px] font-medium text-white transition hover:bg-white/15"
              title="隐藏全部控制栏并从 00:00 自动播放（快捷键 H）"
            >
              <Maximize2 className="h-3.5 w-3.5 text-[#38bdf8]" />
              纯净录屏 (H)
            </button>

            {/* One-Click Browser WebM Export */}
            <button
              type="button"
              onClick={() => void startWebmRecording()}
              className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[12.5px] font-semibold transition ${
                recording
                  ? "bg-[#ff3b30] text-white"
                  : "bg-[#007aff] text-white shadow-[0_6px_18px_-4px_rgba(0,122,255,0.65)] hover:bg-[#1a88ff]"
              }`}
            >
              {recording ? (
                <>
                  <Square className="h-3.5 w-3.5 fill-white" />
                  停止导出
                </>
              ) : (
                <>
                  <Camera className="h-3.5 w-3.5" />
                  录制 WebM
                </>
              )}
            </button>
          </div>
        </header>
      )}

      {/* Main Responsive Scaled Stage Container */}
      <main
        ref={stageHostRef}
        className="relative flex flex-1 items-center justify-center overflow-hidden"
      >
        <div
          className={`relative shrink-0 overflow-hidden bg-black ${
            cleanMode
              ? ""
              : "rounded-[18px] shadow-[0_32px_90px_rgba(0,0,0,0.65)] ring-1 ring-white/15"
          }`}
          style={{
            width: stageW * scale,
            height: stageH * scale,
          }}
        >
          {/* Fixed Canonical Resolution Stage (1920x1080 or 1080x1920) */}
          <div
            className="relative origin-top-left overflow-hidden bg-[#060911]"
            style={{
              width: stageW,
              height: stageH,
              transform: `scale(${scale})`,
            }}
          >
            <SceneChaos t={time} aspect={aspect} />
            <SceneWorkbench t={time} aspect={aspect} />
            <SceneDesignMagic t={time} aspect={aspect} />
            <SceneAiAndBatch t={time} aspect={aspect} />
            <SceneOpenSource t={time} aspect={aspect} />
            <SceneFinale t={time} aspect={aspect} />

            {/* Subtle Organic Film Grain Pass */}
            <div className="film-grain pointer-events-none absolute inset-0 z-40 opacity-[0.06]" />
          </div>
        </div>

        {/* Transient Clean Mode Hint (Auto-fades in 2.4s so recordings stay spotless) */}
        {cleanMode && cleanHintVisible && (
          <div className="pointer-events-none absolute top-5 right-5 z-50 inline-flex items-center gap-2 rounded-full bg-black/75 px-4 py-2 text-[13px] font-medium text-white/90 backdrop-blur-md">
            <EyeOff className="h-4 w-4 text-[#38bdf8]" />
            <span>纯净录制模式 · 按 H 或 Esc 返回导演台</span>
          </div>
        )}

        {/* Toast Notification */}
        {statusMessage && !cleanMode && (
          <div className="absolute bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full border border-white/15 bg-[#121724]/95 px-5 py-2.5 text-[13px] font-medium text-white shadow-xl backdrop-blur-xl">
            {statusMessage}
          </div>
        )}
      </main>

      {/* Bottom Interactive Timeline & Chapter Control Deck (Hidden in Clean Mode) */}
      {!cleanMode && (
        <footer className="z-30 shrink-0 border-t border-white/10 bg-[#121724]/95 px-5 py-3 text-white backdrop-blur-xl">
          {/* Chapter Pill Rail */}
          <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-1.5">
              {SCENES.map((sc) => {
                const active = currentScene.id === sc.id;
                return (
                  <button
                    key={sc.id}
                    type="button"
                    onClick={() => seekTo(sc.start + 0.05)}
                    className={`rounded-full px-3 py-1 text-[12px] font-medium transition ${
                      active
                        ? "bg-[#007aff] text-white shadow-sm"
                        : "bg-white/[0.06] text-white/65 hover:bg-white/12 hover:text-white"
                    }`}
                  >
                    {sc.shortLabel}
                  </button>
                );
              })}
            </div>

            <div className="hidden items-center gap-2 text-[12px] text-white/65 md:flex">
              <Film className="h-3.5 w-3.5 text-[#38bdf8]" />
              <span>{currentScene.title}</span>
            </div>
          </div>

          {/* Scrub Bar + Transport Controls */}
          <div className="flex items-center gap-4">
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={togglePlay}
                className="flex h-9 w-9 items-center justify-center rounded-full bg-white text-[#121724] transition hover:bg-white/90"
                title="播放 / 暂停 (Space)"
              >
                {playing ? (
                  <Pause className="h-4 w-4 fill-current" />
                ) : (
                  <Play className="ml-0.5 h-4 w-4 fill-current" />
                )}
              </button>
              <button
                type="button"
                onClick={restartFilm}
                className="flex h-9 w-9 items-center justify-center rounded-full bg-white/[0.08] text-white/85 transition hover:bg-white/15"
                title="从头重播 (R)"
              >
                <RotateCcw className="h-4 w-4" />
              </button>
              <button
                type="button"
                onClick={toggleMute}
                className={`flex h-9 w-9 items-center justify-center rounded-full transition ${
                  muted
                    ? "bg-white/[0.08] text-white/65 hover:bg-white/15"
                    : "bg-[#248a3d]/25 text-[#4ade80]"
                }`}
                title="开关 Web Audio 合成音效 (M)"
              >
                {muted ? (
                  <VolumeX className="h-4 w-4" />
                ) : (
                  <Volume2 className="h-4 w-4" />
                )}
              </button>
            </div>

            {/* Scrubber Track with Chapter Ticks */}
            <div className="relative flex flex-1 items-center">
              <div className="relative h-2 w-full overflow-hidden rounded-full bg-white/15">
                <div
                  className="h-full rounded-full bg-gradient-to-r from-[#007aff] to-[#38bdf8]"
                  style={{ width: `${progressPct}%` }}
                />
                {SCENES.slice(1).map((sc) => (
                  <span
                    key={sc.id}
                    className="pointer-events-none absolute top-0 bottom-0 w-[1.5px] bg-black/50"
                    style={{ left: `${(sc.start / TOTAL_DURATION) * 100}%` }}
                  />
                ))}
              </div>
              <input
                type="range"
                min={0}
                max={TOTAL_DURATION}
                step={0.01}
                value={time}
                onChange={(e) => seekTo(Number(e.target.value))}
                aria-label="宣传片时间轴进度"
                className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
              />
            </div>

            {/* Timecode + Speed + Loop */}
            <div className="flex items-center gap-2.5">
              <span className="tabular-nums font-mono text-[12.5px] text-white/85">
                {formatTimecode(time)}{" "}
                <span className="text-white/40">
                  / {formatTimecode(TOTAL_DURATION)}
                </span>
              </span>

              <button
                type="button"
                onClick={() =>
                  setSpeed((s) => (s === 1 ? 1.25 : s === 1.25 ? 0.75 : 1))
                }
                className="rounded-full bg-white/[0.08] px-2.5 py-1 font-mono text-[11.5px] font-semibold text-white/80 hover:bg-white/15"
                title="切换倍速"
              >
                {speed}x
              </button>

              <button
                type="button"
                onClick={() => setLoop((l) => !l)}
                className={`flex h-8 w-8 items-center justify-center rounded-full transition ${
                  loop
                    ? "bg-[#007aff]/25 text-[#60a5fa]"
                    : "bg-white/[0.06] text-white/45 hover:text-white/75"
                }`}
                title="循环播放"
              >
                <Repeat className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </footer>
      )}
    </div>
  );
}
