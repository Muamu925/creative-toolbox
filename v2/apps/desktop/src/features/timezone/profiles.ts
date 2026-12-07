import { isSupportedTimezoneId, toProcessTzEnvValue } from "./catalog.ts";

export type AppTargetKind = "macos_app" | "windows_exe" | "windows_msix" | "cli";
export type LinkedAccountTool = "none" | "cc-switch" | "cockpit-tools";

export interface AppLaunchProfile {
  id: string;
  name: string;
  appPath: string;
  appKind: AppTargetKind;
  args?: string[];
  workingDir?: string;
  timezone: string;
  proxyUrl?: string;
  locale?: string;
  isolatedDataDir?: string;
  extraEnv: Record<string, string>;
  linkedTool: LinkedAccountTool;
  linkedProfileRef?: string;
  preLaunchHook?: string;
  hookArgs?: string[];
  hookTimeoutSecs?: number;
  notes?: string;
}

export interface BackendHookSpec {
  executable: string;
  args: string[];
  timeout_secs: number;
}

export interface BackendLauncherProfile {
  schema_version: number;
  id: string;
  name: string;
  target: string;
  app_kind: AppTargetKind;
  args: string[];
  working_dir?: string | null;
  timezone: string;
  locale?: string | null;
  proxy_url?: string | null;
  isolated_data_dir?: string | null;
  env_overrides: Record<string, string>;
  linked_tool: LinkedAccountTool;
  linked_profile_ref?: string | null;
  hook?: BackendHookSpec | null;
  notes?: string | null;
}

export interface DiscoveredApp {
  name: string;
  path: string;
  app_kind: AppTargetKind;
  bundle_id?: string | null;
}

export interface LinkedToolStatus {
  tool: LinkedAccountTool;
  name: string;
  installed: boolean;
  app_path?: string | null;
  config_dir?: string | null;
  profile_hints: string[];
}

export interface HookPreflight {
  executable_path: string;
  args: string[];
  executable_sha256: string;
  fingerprint: string;
  already_approved: boolean;
  requires_approval: boolean;
  changed_since_last_approval: boolean;
}

export interface LaunchPlan {
  profile_id: string;
  profile_name: string;
  app_kind: AppTargetKind;
  resolved_target: string;
  args: string[];
  working_dir?: string | null;
  isolated_data_dir?: string | null;
  injected_env: Record<string, string>;
  linked_tool: LinkedAccountTool;
  linked_profile_ref?: string | null;
  hook_check?: HookPreflight | null;
  warnings: string[];
  plan_digest: string;
}

export interface LaunchReceipt {
  profile_id: string;
  resolved_target: string;
  pid?: number | null;
  injected_env_keys: string[];
  hook_executed: boolean;
  hook_stdout?: string | null;
  hook_stderr?: string | null;
  launched_at: string;
  warnings: string[];
}

export interface PublicIpTimezoneHint {
  ip: string;
  timezone: string;
  country?: string | null;
  city?: string | null;
}

export interface ProfileValidationResult {
  valid: boolean;
  errors: string[];
  warnings: string[];
}

const ENV_KEY_RE = /^[A-Z_][A-Z0-9_]*$/;

const FORBIDDEN_ENV_KEYS = new Set([
  "LD_PRELOAD",
  "LD_LIBRARY_PATH",
  "DYLD_INSERT_LIBRARIES",
  "DYLD_LIBRARY_PATH",
  "DYLD_FRAMEWORK_PATH",
  "NODE_OPTIONS",
  "PYTHONSTARTUP",
  "BASH_ENV",
  "ENV",
]);

const PROXY_SCHEMES = ["http://", "https://", "socks5://", "socks5h://"];

function isAbsolutePathLike(p: string): boolean {
  return p.startsWith("/") || /^[A-Za-z]:[\\/]/.test(p) || p.startsWith("\\\\");
}

export function validateLaunchProfile(profile: AppLaunchProfile): ProfileValidationResult {
  const errors: string[] = [];
  const warnings: string[] = [];

  if (!profile.name.trim()) {
    errors.push("档案名称不能为空");
  }
  if (!profile.appPath.trim()) {
    errors.push("目标应用路径或包标识不能为空");
  }
  if (!profile.timezone.trim() || !isSupportedTimezoneId(profile.timezone.trim())) {
    errors.push(`不支持的时区标识：${profile.timezone}`);
  }

  if (profile.proxyUrl && profile.proxyUrl.trim().length > 0) {
    const trimmed = profile.proxyUrl.trim().toLowerCase();
    const okScheme = PROXY_SCHEMES.some((s) => trimmed.startsWith(s));
    if (!okScheme) {
      errors.push("代理地址必须以 http://、https://、socks5:// 或 socks5h:// 开头");
    }
  }

  for (const [key, val] of Object.entries(profile.extraEnv)) {
    if (!ENV_KEY_RE.test(key)) {
      errors.push(`环境变量名非法（仅允许大写字母、数字和下划线）：${key}`);
    }
    const upper = key.toUpperCase();
    if (
      FORBIDDEN_ENV_KEYS.has(upper) ||
      upper.startsWith("LD_") ||
      upper.startsWith("DYLD_")
    ) {
      errors.push(`出于安全策略，禁止注入高危动态库/运行时劫持环境变量：${key}`);
    }
    if (val.includes("\0")) {
      errors.push(`环境变量 ${key} 包含非法空字符`);
    }
  }

  if (profile.linkedTool !== "none" && !profile.linkedProfileRef?.trim()) {
    warnings.push(`已选择联动 ${profile.linkedTool}，建议填写关联的配置档案名或实例目录标识`);
  }

  if (profile.preLaunchHook && profile.preLaunchHook.trim().length > 0) {
    const hookPath = profile.preLaunchHook.trim();
    if (!isAbsolutePathLike(hookPath)) {
      errors.push("启动前 Hook 可执行文件必须使用绝对路径");
    } else {
      warnings.push("启动前 Hook 将在启动目标进程前运行，首次或变更文件后需核对 SHA-256 指纹授权");
    }
  }

  return {
    valid: errors.length === 0,
    errors,
    warnings,
  };
}

export function buildEffectiveEnvPreview(profile: AppLaunchProfile): Record<string, string> {
  const env: Record<string, string> = {};
  if (profile.timezone.trim()) {
    env.TZ = toProcessTzEnvValue(profile.timezone.trim());
  }
  if (profile.locale && profile.locale.trim()) {
    env.LANG = profile.locale.trim();
  }
  if (profile.proxyUrl && profile.proxyUrl.trim()) {
    const proxy = profile.proxyUrl.trim();
    env.HTTP_PROXY = proxy;
    env.HTTPS_PROXY = proxy;
    env.ALL_PROXY = proxy;
  }
  for (const [k, v] of Object.entries(profile.extraEnv)) {
    const upper = k.toUpperCase();
    if (
      ENV_KEY_RE.test(k) &&
      !FORBIDDEN_ENV_KEYS.has(upper) &&
      !upper.startsWith("LD_") &&
      !upper.startsWith("DYLD_")
    ) {
      env[k] = v;
    }
  }
  return env;
}

export function createDefaultLaunchProfile(id: string): AppLaunchProfile {
  return {
    id,
    name: "新建应用启动档案",
    appPath: "",
    appKind: "macos_app",
    args: [],
    workingDir: "",
    timezone: "America/Los_Angeles",
    proxyUrl: "",
    locale: "",
    isolatedDataDir: "",
    extraEnv: {},
    linkedTool: "none",
    linkedProfileRef: "",
    preLaunchHook: "",
    hookArgs: [],
    hookTimeoutSecs: 15,
    notes: "",
  };
}

function trimOrNull(val?: string | null): string | null {
  const trimmed = val?.trim();
  return trimmed && trimmed.length > 0 ? trimmed : null;
}

export function toBackendProfile(profile: AppLaunchProfile): BackendLauncherProfile {
  const hookExe = trimOrNull(profile.preLaunchHook);
  return {
    schema_version: 1,
    id: profile.id,
    name: profile.name.trim(),
    target: profile.appPath.trim(),
    app_kind: profile.appKind,
    args: (profile.args ?? []).filter((a) => a.length > 0),
    working_dir: trimOrNull(profile.workingDir),
    timezone: profile.timezone.trim(),
    locale: trimOrNull(profile.locale),
    proxy_url: trimOrNull(profile.proxyUrl),
    isolated_data_dir: trimOrNull(profile.isolatedDataDir),
    env_overrides: { ...profile.extraEnv },
    linked_tool: profile.linkedTool,
    linked_profile_ref: trimOrNull(profile.linkedProfileRef),
    hook: hookExe
      ? {
          executable: hookExe,
          args: (profile.hookArgs ?? []).filter((a) => a.length > 0),
          timeout_secs: profile.hookTimeoutSecs ?? 15,
        }
      : null,
    notes: trimOrNull(profile.notes),
  };
}

export function fromBackendProfile(raw: BackendLauncherProfile): AppLaunchProfile {
  return {
    id: raw.id,
    name: raw.name ?? "",
    appPath: raw.target ?? "",
    appKind: raw.app_kind ?? "macos_app",
    args: raw.args ?? [],
    workingDir: raw.working_dir ?? "",
    timezone: raw.timezone ?? "UTC",
    locale: raw.locale ?? "",
    proxyUrl: raw.proxy_url ?? "",
    isolatedDataDir: raw.isolated_data_dir ?? "",
    extraEnv: raw.env_overrides ?? {},
    linkedTool: raw.linked_tool ?? "none",
    linkedProfileRef: raw.linked_profile_ref ?? "",
    preLaunchHook: raw.hook?.executable ?? "",
    hookArgs: raw.hook?.args ?? [],
    hookTimeoutSecs: raw.hook?.timeout_secs ?? 15,
    notes: raw.notes ?? "",
  };
}
