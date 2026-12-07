import { LayoutGroup, motion } from "motion/react";

export interface SegmentedOption {
  id: string;
  label: string;
}

interface SegmentedTabsProps {
  id: string;
  options: SegmentedOption[];
  value: string;
  onChange: (value: string) => void;
  size?: "sm" | "md";
  disabled?: boolean;
}

/**
 * macOS segmented control with spring-gliding capsule indicator.
 */
export function SegmentedTabs({
  id,
  options,
  value,
  onChange,
  size = "md",
  disabled = false,
}: SegmentedTabsProps) {
  return (
    <LayoutGroup id={id}>
      <div
        role="tablist"
        className="inline-flex flex-wrap items-center gap-0.5 rounded-full bg-[var(--bg-pill-search)] p-[2.5px]"
      >
        {options.map((opt) => {
          const active = opt.id === value;
          return (
            <button
              key={opt.id}
              type="button"
              role="tab"
              aria-selected={active}
              disabled={disabled}
              onClick={() => onChange(opt.id)}
              className={`relative rounded-full font-medium whitespace-nowrap transition-colors outline-none focus-visible:ring-2 focus-visible:ring-[var(--apple-blue)] disabled:opacity-50 ${
                size === "sm"
                  ? "px-2.5 py-1 text-[11.5px]"
                  : "px-3.5 py-1 text-[12.5px]"
              } ${
                active
                  ? "text-[var(--ink-primary)]"
                  : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
              }`}
            >
              {active && (
                <motion.span
                  layoutId={`seg-pill-${id}`}
                  transition={{
                    type: "spring",
                    stiffness: 460,
                    damping: 34,
                    mass: 0.75,
                  }}
                  className="absolute inset-0 rounded-full bg-[var(--bg-group-elevated)]"
                  style={{
                    boxShadow:
                      "0 1px 3px rgba(0,0,0,0.1), 0 0 0 0.5px rgba(0,0,0,0.05)",
                  }}
                />
              )}
              <span className="relative z-10">{opt.label}</span>
            </button>
          );
        })}
      </div>
    </LayoutGroup>
  );
}
