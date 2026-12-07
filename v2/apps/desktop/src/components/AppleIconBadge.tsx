import type { LucideIcon } from "lucide-react";

export type AppleBadgeTone =
  | "blue"
  | "indigo"
  | "purple"
  | "pink"
  | "cyan"
  | "teal"
  | "green"
  | "orange"
  | "red"
  | "gray"
  | "graphite";

const TONE_GRADIENTS: Record<AppleBadgeTone, string> = {
  blue: "linear-gradient(180deg, #3399FF 0%, #007AFF 100%)",
  indigo: "linear-gradient(180deg, #6E6CE8 0%, #5856D6 100%)",
  purple: "linear-gradient(180deg, #BF5AF2 0%, #8944AB 100%)",
  pink: "linear-gradient(180deg, #FF4F79 0%, #FF2D55 100%)",
  cyan: "linear-gradient(180deg, #5AC8FA 0%, #007AFF 100%)",
  teal: "linear-gradient(180deg, #4CD1E0 0%, #24A4B8 100%)",
  green: "linear-gradient(180deg, #4CD964 0%, #28B84C 100%)",
  orange: "linear-gradient(180deg, #FFB340 0%, #FF9500 100%)",
  red: "linear-gradient(180deg, #FF5E57 0%, #FF3B30 100%)",
  gray: "linear-gradient(180deg, #A2A2A7 0%, #838388 100%)",
  graphite: "linear-gradient(180deg, #6E6E73 0%, #48484A 100%)",
};

interface AppleIconBadgeProps {
  icon: LucideIcon;
  tone: AppleBadgeTone;
  size?: "sm" | "md" | "lg";
}

export function AppleIconBadge({
  icon: Icon,
  tone,
  size = "sm",
}: AppleIconBadgeProps) {
  const boxClass =
    size === "lg"
      ? "h-12 w-12 rounded-[13px]"
      : size === "md"
      ? "h-7 w-7 rounded-[7.5px]"
      : "h-[22px] w-[22px] rounded-[6px]";

  const iconClass =
    size === "lg"
      ? "h-6 w-6"
      : size === "md"
      ? "h-4 w-4"
      : "h-[13px] w-[13px]";

  return (
    <span
      aria-hidden="true"
      className={`inline-flex shrink-0 items-center justify-center text-white ${boxClass}`}
      style={{
        background: TONE_GRADIENTS[tone],
        boxShadow:
          "inset 0 0.5px 0 rgba(255,255,255,0.42), 0 1px 2px rgba(0,0,0,0.14)",
      }}
    >
      <Icon className={iconClass} strokeWidth={2} />
    </span>
  );
}
