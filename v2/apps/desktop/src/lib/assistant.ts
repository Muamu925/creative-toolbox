import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isTauriRuntime } from "./tauri";

export type ProviderPreset = "deepseek" | "openai_compatible";

export interface AssistantConfigView {
  provider_preset: ProviderPreset;
  base_url: string;
  model: string;
  has_api_key: boolean;
  api_key_masked?: string | null;
  include_local_docs: boolean;
  system_prompt_extra: string;
}

export interface AssistantConfigUpdate {
  provider_preset: ProviderPreset;
  base_url: string;
  model: string;
  api_key: string | null;
  include_local_docs: boolean;
  system_prompt_extra: string;
}

export interface ChatMessage {
  role: "user" | "assistant";
  content: string;
}

export interface DocSnippet {
  source: string;
  title: string;
  excerpt: string;
  score: number;
}

export interface AssistantReply {
  answer: string;
  model: string;
  referenced_docs: DocSnippet[];
  prompt_tokens?: number | null;
  completion_tokens?: number | null;
  answered_at: string;
}

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (err) {
    if (err instanceof Error) throw err;
    if (err && typeof err === "object" && "message" in err) {
      throw new Error(String(err.message));
    }
    throw new Error(String(err));
  }
}

export async function getAssistantConfig(): Promise<AssistantConfigView> {
  if (!isTauriRuntime()) {
    return {
      provider_preset: "deepseek",
      base_url: "https://api.deepseek.com/v1",
      model: "deepseek-chat",
      has_api_key: false,
      api_key_masked: null,
      include_local_docs: true,
      system_prompt_extra: "",
    };
  }
  return invoke<AssistantConfigView>("get_assistant_config");
}

export async function saveAssistantConfig(
  update: AssistantConfigUpdate
): Promise<AssistantConfigView> {
  return invoke<AssistantConfigView>("save_assistant_config", { update });
}

export async function searchAssistantDocs(
  query: string,
  limit = 5
): Promise<DocSnippet[]> {
  if (!isTauriRuntime()) return [];
  return invoke<DocSnippet[]>("search_assistant_docs", { query, limit });
}

export interface StreamChunkPayload {
  request_id: string;
  content_delta: string;
  reasoning_delta: string;
  model?: string | null;
}

export async function askAssistant(
  message: string,
  history: ChatMessage[]
): Promise<AssistantReply> {
  return invoke<AssistantReply>("ask_assistant", { message, history });
}

export async function askAssistantStream(
  requestId: string,
  message: string,
  history: ChatMessage[],
  pageContext: string | null,
  onChunk: (payload: StreamChunkPayload) => void
): Promise<AssistantReply> {
  if (!isTauriRuntime()) {
    throw new Error("请在桌面客户端中发起在线流式对话");
  }
  let unlisten: UnlistenFn | null = null;
  try {
    unlisten = await listen<StreamChunkPayload>("assistant://chunk", (ev) => {
      if (ev.payload && ev.payload.request_id === requestId) {
        onChunk(ev.payload);
      }
    });
    return await invoke<AssistantReply>("ask_assistant_stream", {
      requestId,
      message,
      history,
      pageContext,
    });
  } finally {
    if (unlisten) {
      unlisten();
    }
  }
}

export async function cancelAssistantStream(requestId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("cancel_assistant_stream", { requestId });
}

export async function toggleAssistantFloatingWindow(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("toggle_assistant_floating_window");
}

export async function toggleTelemetryHudWindow(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("toggle_telemetry_hud_window");
}

export async function setCurrentWindowAlwaysOnTop(pinned: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("set_current_window_always_on_top", { pinned });
}

export async function hideCurrentWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("hide_current_window");
}
