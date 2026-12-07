import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import type {
  BackendLauncherProfile,
  DiscoveredApp,
  LaunchPlan,
  LaunchReceipt,
  LinkedToolStatus,
  PublicIpTimezoneHint,
} from "../features/timezone/profiles";
import { isTauriRuntime } from "./tauri";

export interface LauncherApiError extends Error {
  code?: string;
  detail?: string;
}

async function invokeLauncher<T>(
  command: string,
  args?: Record<string, unknown>
): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error("当前处于浏览器预览模式，请在 Tauri 桌面客户端中执行本地操作。");
  }
  try {
    return await tauriInvoke<T>(command, args);
  } catch (err) {
    if (err instanceof Error) throw err;
    if (err && typeof err === "object" && "message" in err) {
      const apiErr = new Error(String(err.message)) as LauncherApiError;
      if ("code" in err && err.code !== undefined) {
        apiErr.code = String(err.code);
      }
      if ("detail" in err && err.detail !== undefined) {
        apiErr.detail = String(err.detail);
      }
      throw apiErr;
    }
    throw new Error(String(err));
  }
}

export async function listLaunchProfiles(): Promise<BackendLauncherProfile[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invokeLauncher<BackendLauncherProfile[]>("list_launch_profiles");
}

export async function saveLaunchProfile(
  profile: BackendLauncherProfile
): Promise<BackendLauncherProfile[]> {
  return invokeLauncher<BackendLauncherProfile[]>("save_launch_profile", { profile });
}

export async function deleteLaunchProfile(
  profileId: string
): Promise<BackendLauncherProfile[]> {
  return invokeLauncher<BackendLauncherProfile[]>("delete_launch_profile", { profileId });
}

export async function discoverLocalApps(): Promise<DiscoveredApp[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invokeLauncher<DiscoveredApp[]>("discover_local_apps");
}

export async function detectLinkedAccountTools(): Promise<LinkedToolStatus[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invokeLauncher<LinkedToolStatus[]>("detect_linked_account_tools");
}

export async function preflightLaunchProfile(
  profile: BackendLauncherProfile
): Promise<LaunchPlan> {
  return invokeLauncher<LaunchPlan>("preflight_launch_profile", { profile });
}

export async function executeLaunchProfile(
  profileId: string,
  approveHookFingerprint?: string | null
): Promise<LaunchReceipt> {
  return invokeLauncher<LaunchReceipt>("execute_launch_profile", {
    profileId,
    approveHookFingerprint: approveHookFingerprint ?? null,
  });
}

export async function probePublicIpTimezone(): Promise<PublicIpTimezoneHint> {
  return invokeLauncher<PublicIpTimezoneHint>("probe_public_ip_timezone");
}
