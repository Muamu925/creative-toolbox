/**
 * Procedural Web Audio API foley & ambient harmonic cue synthesizer.
 * Zero external audio assets required — produces crisp Apple-style glass taps,
 * optical sweep whooshes, mechanical keycap clicks, and warm harmonic swells.
 */

interface AudioCue {
  time: number;
  kind:
    | "alert_pop"
    | "laser_sweep"
    | "bloom_chord"
    | "step_ping"
    | "verify_chime"
    | "ocr_scan"
    | "ocr_morph"
    | "whoosh_soft"
    | "keycap"
    | "dark_swell"
    | "type_tick"
    | "constellation"
    | "finale_chord";
  pitch?: number;
}

const CUES: AudioCue[] = [
  // Scene 1: Chaos alerts
  { time: 0.35, kind: "alert_pop", pitch: 240 },
  { time: 0.78, kind: "alert_pop", pitch: 215 },
  { time: 1.22, kind: "alert_pop", pitch: 260 },
  { time: 1.65, kind: "alert_pop", pitch: 196 },
  { time: 2.08, kind: "alert_pop", pitch: 230 },
  { time: 3.55, kind: "laser_sweep" },
  // Scene 2: Liquid Glass bloom
  { time: 6.25, kind: "bloom_chord" },
  { time: 9.6, kind: "whoosh_soft" },
  // Scene 3A: L0 -> L3 evidence
  { time: 13.7, kind: "step_ping", pitch: 523.25 },
  { time: 14.3, kind: "step_ping", pitch: 587.33 },
  { time: 14.9, kind: "step_ping", pitch: 659.25 },
  { time: 15.5, kind: "verify_chime" },
  // Scene 3B: Outline -> Text morph
  { time: 17.55, kind: "ocr_scan" },
  { time: 19.25, kind: "ocr_morph" },
  // Scene 3C: Safe cleaner & color fan
  { time: 21.4, kind: "whoosh_soft" },
  { time: 22.8, kind: "step_ping", pitch: 783.99 },
  // Scene 4: Cmd+J AI & Batch
  { time: 24.85, kind: "keycap", pitch: 420 },
  { time: 25.05, kind: "keycap", pitch: 560 },
  { time: 28.9, kind: "verify_chime" },
  // Scene 5: Open Source co-creation
  { time: 31.6, kind: "dark_swell" },
  { time: 32.3, kind: "type_tick" },
  { time: 32.55, kind: "type_tick" },
  { time: 32.8, kind: "type_tick" },
  { time: 33.05, kind: "type_tick" },
  { time: 33.3, kind: "type_tick" },
  { time: 33.55, kind: "type_tick" },
  { time: 33.8, kind: "type_tick" },
  { time: 34.05, kind: "type_tick" },
  { time: 34.7, kind: "constellation" },
  // Scene 6: Finale
  { time: 39.4, kind: "finale_chord" },
];

export class PromoSoundEngine {
  private ctx: AudioContext | null = null;
  private muted = false;

  public setMuted(muted: boolean) {
    this.muted = muted;
  }

  public isMuted(): boolean {
    return this.muted;
  }

  public unlock() {
    if (typeof window === "undefined") return;
    if (!this.ctx) {
      const Ctor =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext?: typeof AudioContext })
          .webkitAudioContext;
      if (Ctor) {
        this.ctx = new Ctor();
      }
    }
    if (this.ctx && this.ctx.state === "suspended") {
      void this.ctx.resume();
    }
  }

  public triggerWindow(prevTime: number, currTime: number) {
    if (this.muted || currTime <= prevTime || currTime - prevTime > 0.35) {
      return;
    }
    if (!this.ctx || this.ctx.state !== "running") return;
    for (const cue of CUES) {
      if (cue.time > prevTime && cue.time <= currTime) {
        this.playCue(cue);
      }
    }
  }

  private playCue(cue: AudioCue) {
    const ctx = this.ctx;
    if (!ctx) return;
    const now = ctx.currentTime;

    switch (cue.kind) {
      case "alert_pop": {
        this.tone(ctx, now, cue.pitch ?? 220, "triangle", 0.08, 0.06, 0.72);
        break;
      }
      case "laser_sweep": {
        this.sweep(ctx, now, 160, 1280, 0.55, 0.09);
        this.noiseSweep(ctx, now, 400, 3200, 0.6, 0.055);
        break;
      }
      case "bloom_chord": {
        // Warm Cmaj9 Apple-style harmonic swell
        const freqs = [261.63, 329.63, 392.0, 493.88, 587.33];
        freqs.forEach((f, idx) => {
          this.pad(ctx, now + idx * 0.035, f, 1.8, 0.032);
        });
        break;
      }
      case "step_ping": {
        this.tone(ctx, now, cue.pitch ?? 587.33, "sine", 0.16, 0.055, 1.0);
        break;
      }
      case "verify_chime": {
        this.tone(ctx, now, 659.25, "sine", 0.24, 0.06, 1.0);
        this.tone(ctx, now + 0.08, 987.77, "sine", 0.42, 0.055, 1.0);
        break;
      }
      case "ocr_scan": {
        this.sweep(ctx, now, 320, 960, 0.9, 0.04);
        break;
      }
      case "ocr_morph": {
        this.tone(ctx, now, 523.25, "sine", 0.3, 0.055, 1.0);
        this.tone(ctx, now + 0.06, 659.25, "sine", 0.35, 0.05, 1.0);
        this.tone(ctx, now + 0.12, 1046.5, "sine", 0.5, 0.045, 1.0);
        break;
      }
      case "whoosh_soft": {
        this.noiseSweep(ctx, now, 260, 1400, 0.42, 0.04);
        break;
      }
      case "keycap": {
        this.tone(ctx, now, cue.pitch ?? 480, "triangle", 0.045, 0.07, 0.55);
        this.noiseSweep(ctx, now, 1800, 3600, 0.03, 0.045);
        break;
      }
      case "dark_swell": {
        this.pad(ctx, now, 110.0, 1.6, 0.055);
        this.pad(ctx, now + 0.08, 164.81, 1.5, 0.038);
        this.pad(ctx, now + 0.15, 220.0, 1.4, 0.03);
        break;
      }
      case "type_tick": {
        const jitter = 900 + Math.random() * 450;
        this.tone(ctx, now, jitter, "square", 0.018, 0.016, 0.8);
        break;
      }
      case "constellation": {
        const notes = [392.0, 493.88, 587.33, 783.99];
        notes.forEach((f, idx) => {
          this.tone(ctx, now + idx * 0.055, f, "sine", 0.45, 0.04, 1.0);
        });
        break;
      }
      case "finale_chord": {
        const freqs = [261.63, 392.0, 493.88, 523.25, 659.25, 783.99];
        freqs.forEach((f, idx) => {
          this.pad(ctx, now + idx * 0.045, f, 2.8, 0.028);
        });
        break;
      }
    }
  }

  private tone(
    ctx: AudioContext,
    start: number,
    freq: number,
    type: OscillatorType,
    dur: number,
    peak: number,
    endFreqRatio: number
  ) {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, start);
    if (endFreqRatio !== 1) {
      osc.frequency.exponentialRampToValueAtTime(
        Math.max(40, freq * endFreqRatio),
        start + dur
      );
    }
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.exponentialRampToValueAtTime(peak, start + Math.min(0.014, dur * 0.25));
    gain.gain.exponentialRampToValueAtTime(0.0001, start + dur);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(start);
    osc.stop(start + dur + 0.02);
  }

  private pad(
    ctx: AudioContext,
    start: number,
    freq: number,
    dur: number,
    peak: number
  ) {
    const osc = ctx.createOscillator();
    const filter = ctx.createBiquadFilter();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(freq, start);
    filter.type = "lowpass";
    filter.frequency.setValueAtTime(1600, start);
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.linearRampToValueAtTime(peak, start + dur * 0.22);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + dur);
    osc.connect(filter);
    filter.connect(gain);
    gain.connect(ctx.destination);
    osc.start(start);
    osc.stop(start + dur + 0.05);
  }

  private sweep(
    ctx: AudioContext,
    start: number,
    f0: number,
    f1: number,
    dur: number,
    peak: number
  ) {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(f0, start);
    osc.frequency.exponentialRampToValueAtTime(f1, start + dur);
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.linearRampToValueAtTime(peak, start + dur * 0.25);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + dur);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(start);
    osc.stop(start + dur + 0.03);
  }

  private noiseSweep(
    ctx: AudioContext,
    start: number,
    f0: number,
    f1: number,
    dur: number,
    peak: number
  ) {
    const length = Math.max(1, Math.floor(ctx.sampleRate * dur));
    const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < length; i++) {
      data[i] = Math.random() * 2 - 1;
    }
    const src = ctx.createBufferSource();
    src.buffer = buffer;
    const filter = ctx.createBiquadFilter();
    filter.type = "bandpass";
    filter.Q.setValueAtTime(2.4, start);
    filter.frequency.setValueAtTime(f0, start);
    filter.frequency.exponentialRampToValueAtTime(f1, start + dur);
    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.linearRampToValueAtTime(peak, start + dur * 0.3);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + dur);
    src.connect(filter);
    filter.connect(gain);
    gain.connect(ctx.destination);
    src.start(start);
    src.stop(start + dur + 0.03);
  }
}
