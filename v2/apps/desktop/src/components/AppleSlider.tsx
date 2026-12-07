interface AppleSliderProps {
  id?: string;
  min: number;
  max: number;
  step?: number;
  value: number;
  disabled?: boolean;
  onChange: (next: number) => void;
}

/**
 * macOS 26 (Tahoe) blue-filled track slider with wide frosted white capsule thumb.
 */
export function AppleSlider({
  id,
  min,
  max,
  step = 1,
  value,
  disabled,
  onChange,
}: AppleSliderProps) {
  const span = Math.max(max - min, 0.0001);
  const ratio = Math.min(1, Math.max(0, (value - min) / span));
  const percent = ratio * 100;

  return (
    <div className="relative flex h-[22px] w-full items-center select-none">
      {/* Track */}
      <div className="relative h-[5px] w-full overflow-hidden rounded-full bg-[var(--bg-switch-off)]">
        <div
          className="h-full rounded-full bg-[var(--apple-blue)]"
          style={{ width: `${percent}%` }}
        />
      </div>

      {/* Tahoe wide white capsule thumb */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute top-1/2 h-[16px] w-[26px] -translate-y-1/2 rounded-full bg-white"
        style={{
          left: `calc(${percent}% - ${ratio * 26}px)`,
          boxShadow:
            "0 1.5px 4px rgba(0,0,0,0.22), 0 0 0 0.5px rgba(0,0,0,0.08)",
        }}
      />

      {/* Native accessible range overlay */}
      <input
        id={id}
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
        className="absolute inset-0 h-full w-full cursor-pointer opacity-0 disabled:cursor-not-allowed"
      />
    </div>
  );
}
