import React, { lazy, Suspense } from "react";
import ReactDOM from "react-dom/client";
import "./index.css";

const App = lazy(() => import("./App"));
const FloatingAssistantApp = lazy(() =>
  import("./features/assistant/FloatingAssistantApp").then((m) => ({
    default: m.FloatingAssistantApp,
  }))
);
const FloatingTelemetryHud = lazy(() =>
  import("./features/telemetry/FloatingTelemetryHud").then((m) => ({
    default: m.FloatingTelemetryHud,
  }))
);

const windowParam = new URLSearchParams(window.location.search).get("window");

function RootSurface() {
  return (
    <Suspense fallback={null}>
      {windowParam === "assistant" ? (
        <FloatingAssistantApp />
      ) : windowParam === "hud" ? (
        <FloatingTelemetryHud />
      ) : (
        <App />
      )}
    </Suspense>
  );
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RootSurface />
  </React.StrictMode>
);
