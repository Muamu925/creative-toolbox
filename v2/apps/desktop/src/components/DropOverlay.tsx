import { FileUp } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { AppleIconBadge } from "./AppleIconBadge";

interface DropOverlayProps {
  visible: boolean;
  hoveredCount: number;
}

export function DropOverlay({ visible, hoveredCount }: DropOverlayProps) {
  return (
    <AnimatePresence>
      {visible && (
        <motion.div
          aria-live="polite"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.14 }}
          className="pointer-events-none fixed inset-0 flex items-center justify-center bg-black/14 p-8 backdrop-blur-md"
          style={{ zIndex: "var(--z-drop-curtain)" }}
        >
          <motion.div
            initial={{ opacity: 0, scale: 0.95 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.95 }}
            transition={{ type: "spring", stiffness: 440, damping: 32 }}
            className="apple-glass-sidebar flex w-full max-w-[320px] flex-col items-center gap-3 px-8 py-9 text-center"
            style={{ boxShadow: "var(--shadow-floating)" }}
          >
            <AppleIconBadge icon={FileUp} tone="blue" size="lg" />
            <p className="text-[15px] font-semibold tracking-[-0.015em] text-[var(--ink-primary)]">
              {hoveredCount > 0 ? `松开载入 ${hoveredCount} 个文件` : "松开载入文件"}
            </p>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
