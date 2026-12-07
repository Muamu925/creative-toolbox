export type PluginKind = "cli-tool" | "app-launcher" | "host-script" | "web-panel";

export type Permission =
  | "fs.read"
  | "fs.write"
  | "net.http"
  | "process.spawn"
  | "host.illustrator"
  | "host.photoshop"
  | "clipboard"
  | "system.fonts"
  | "runtime.download";

export interface RuntimeRequirement {
  id: string;
  kind: "builtin" | "external";
  label: string;
}

export type ConfigFieldType = "text" | "number" | "slider" | "boolean" | "select" | "path";

export interface SelectOption {
  value: string;
  label: string;
}

export interface ConfigField {
  key: string;
  label: string;
  field_type: ConfigFieldType;
  description?: string | null;
  default?: unknown;
  min?: number | null;
  max?: number | null;
  step?: number | null;
  options: SelectOption[];
  required: boolean;
}

export interface CliAction {
  type: "cli";
  binary: string;
  args_template: string[];
  output_suffix?: string | null;
  input_mode: "single_file" | "multi_file" | "none";
}

export interface LauncherAction {
  type: "launcher";
  target_app?: string | null;
  supports_timezone: boolean;
  supports_proxy: boolean;
  supports_hooks: boolean;
}

export interface HostScriptAction {
  type: "host_script";
  host: string;
  script_entry: string;
}

export type PluginActionSpec = CliAction | LauncherAction | HostScriptAction;

export interface PluginManifest {
  schema_version: number;
  id: string;
  name: string;
  version: string;
  description: string;
  author: string;
  license: string;
  homepage?: string | null;
  kind: PluginKind;
  category: string;
  tags: string[];
  default_enabled: boolean;
  accepted_extensions: string[];
  permissions: Permission[];
  runtime?: RuntimeRequirement | null;
  config_schema: ConfigField[];
  action?: PluginActionSpec | null;
}

export interface PluginRecord {
  manifest: PluginManifest;
  source: "builtin" | "user";
  root_dir: string;
  enabled: boolean;
  config: Record<string, unknown>;
}

export interface PluginLoadError {
  dir: string;
  reason: string;
}

export interface PluginRegistry {
  plugins: PluginRecord[];
  load_errors: PluginLoadError[];
}

export interface FileExecutionResult {
  input_path?: string | null;
  output_path?: string | null;
  success: boolean;
  duration_ms: number;
  output_bytes?: number | null;
  stdout: string;
  stderr: string;
  preview_kind?: string | null;
  preview_content?: string | null;
}

export interface PluginRunReport {
  plugin_id: string;
  total: number;
  succeeded: number;
  failed: number;
  total_duration_ms: number;
  cancelled: boolean;
  items: FileExecutionResult[];
}

export interface DetectedLocation {
  path: string;
  source: "builtin" | "custom" | "managed" | "system_app" | "path";
}

export interface ExternalToolEntry {
  id: string;
  name: string;
  category: string;
  summary: string;
  license: string;
  homepage: string;
  releases_url: string;
  tags: string[];
}

export interface ExternalToolView {
  entry: ExternalToolEntry;
  detected?: DetectedLocation | null;
  custom_path?: string | null;
}

export interface RuntimeSpec {
  id: string;
  name: string;
  description: string;
  kind: string;
  binary_name: string;
  version: string;
  license: string;
  homepage: string;
}

export interface RuntimeView {
  spec: RuntimeSpec;
  detected?: DetectedLocation | null;
  custom_path?: string | null;
}

export interface MarketplaceIndexEntry {
  id: string;
  name: string;
  version: string;
  description: string;
  author: string;
  license: string;
  kind: string;
  category: string;
  status: "installed" | "available" | "planned" | string;
  repo_url?: string | null;
  template_id?: string | null;
  permissions: string[];
  tags: string[];
}

export interface MarketplaceIndex {
  schema_version: number;
  updated_at: string;
  plugins: MarketplaceIndexEntry[];
}

export interface AppPathsInfo {
  data_dir: string;
  user_plugins_dir: string;
  builtin_plugins_dir: string;
  runtimes_dir: string;
  registry_dir: string;
  platform: string;
  recovery_backups: string[];
}

export type NavTab =
  | "workbench"
  | "design"
  | "ai"
  | "runner"
  | "external"
  | "extensions";

export type DesignSubTab = "autosave" | "fonts" | "recovery" | "toolkit";
export type AiSubTab = "launcher" | "assistant";
export type ExtensionsSubTab = "plugins" | "runtimes" | "updates";

export interface NavLocation {
  tab: NavTab;
  designSub?: DesignSubTab;
  aiSub?: AiSubTab;
  extensionsSub?: ExtensionsSubTab;
}
