pub mod manifest;
pub mod registry;
pub mod state;
pub mod storage;

pub use manifest::{
    CliAction, ConfigField, ConfigFieldType, HostScriptAction, InputMode, LauncherAction,
    ManifestError, Permission, PluginActionSpec, PluginKind, PluginManifest, RuntimeKind,
    RuntimeRequirement, SelectOption, SCHEMA_VERSION_V1,
};
pub use registry::{
    import_local_plugin, PluginLoadError, PluginRecord, PluginRegistry, PluginSource, RegistryError,
};
pub use state::{effective_config, resolve_data_dir, PluginEntryState, PluginsState, StateError};
