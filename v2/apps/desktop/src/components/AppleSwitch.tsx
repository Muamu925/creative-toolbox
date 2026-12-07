import { motion } from "motion/react";

interface AppleSwitchProps {
  id?: string;
  checked: boolean;
  disabled?: boolean;
  ariaLabel?: string;
  onChange: (next: boolean) => void;
}

/**
 * macOS 26 (Tahoe) wide-capsule toggle switch with spring thumb physics.
 */
export function AppleSwitch({
  id,
  checked,
  disabled,
  ariaLabel,
  onChange,
}: AppleSwitchProps) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="relative inline-flex h-[24px] w-[42px] shrink-0 cursor-pointer items-center rounded-full p-[2px] transition-colors duration-200 focus-visible:outline-2 focus-visible:outline-[var(--apple-blue)] disabled:cursor-not-allowed disabled:opacity-45"
      style={{
        backgroundColor: checked ? "var(--apple-blue)" : "var(--bg-switch-off)",
        boxShadow: checked
          ? "inset 0 0.5px 1px rgba(0,0,0,0.14)"
          : "inset 0 0.5px 1.5px rgba(0,0,0,0.12)",
      }}
    >
      <motion.span
        layout
        transition={{
          type: "spring",
          stiffness: 520,
          damping: 34,
          mass: 0.7,
        }}
        className="block h-[20px] w-[24px] rounded-full bg-white"
        style={{
          marginLeft: checked ? "auto" : "0px",
          boxShadow:
            "0 1.5px 4px rgba(0,0,0,0.2), 0 0 0 0.5px rgba(0,0,0,0.06)",
        }}
      />
    </button>
  );
}
