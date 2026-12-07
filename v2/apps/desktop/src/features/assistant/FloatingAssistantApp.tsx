import { useCallback, useEffect, useState } from "react";
import {
  getAssistantConfig,
  hideCurrentWindow,
  saveAssistantConfig,
  setCurrentWindowAlwaysOnTop,
  type AssistantConfigUpdate,
  type AssistantConfigView,
} from "../../lib/assistant";
import { useThemeMode } from "../../lib/theme";
import { AssistantDrawer } from "./AssistantDrawer";

export function FloatingAssistantApp() {
  useThemeMode();
  const [config, setConfig] = useState<AssistantConfigView | null>(null);
  const [pinned, setPinned] = useState(true);
  const [toast, setToast] = useState<string | null>(null);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => {
      setToast((prev) => (prev === msg ? null : prev));
    }, 2400);
  }, []);

  useEffect(() => {
    void getAssistantConfig()
      .then(setConfig)
      .catch(() => {});
  }, []);

  const handleSaveConfig = async (update: AssistantConfigUpdate) => {
    const updated = await saveAssistantConfig(update);
    setConfig(updated);
  };

  const handleTogglePin = async () => {
    const next = !pinned;
    setPinned(next);
    try {
      await setCurrentWindowAlwaysOnTop(next);
      notify(next ? "悬浮窗已置顶" : "已取消窗口置顶");
    } catch {
      notify("切换置顶失败");
    }
  };

  return (
    <div className="relative h-screen w-screen overflow-hidden">
      <AssistantDrawer
        mode="window"
        open={true}
        config={config}
        pinned={pinned}
        onSaveConfig={handleSaveConfig}
        onClose={() => void hideCurrentWindow()}
        onTogglePin={() => void handleTogglePin()}
        onNotify={notify}
      />
      {toast && (
        <div className="pointer-events-none fixed bottom-16 left-1/2 z-50 -translate-x-1/2 rounded-full bg-[var(--ink-primary)] px-3 py-1 text-[11.5px] font-medium text-[var(--bg-canvas)] shadow-lg">
          {toast}
        </div>
      )}
    </div>
  );
}
