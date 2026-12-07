pub mod activity;
pub mod shortcut;
pub mod telemetry;

pub use activity::{
    build_dashboard_snapshot, load_activity_state, record_activity_sample, record_rest_break,
    save_activity_state, update_rest_settings, ActivityDashboardSnapshot, ActivityState,
    AppUsageView, CategoryTotals, HourlyBucket, RestReminderConfig, RestReminderStatus,
    SystemActivityError, WeeklyDayBar, ACTIVITY_STATE_FILE,
};
pub use shortcut::{
    create_desktop_shortcut, get_desktop_shortcut_status, remove_desktop_shortcut,
    DesktopShortcutStatus, ShortcutError,
};
pub use telemetry::{
    collect_system_health, probe_running_creative_apps, ChargingState, CreativeCategory,
    DetectedCreativeApp, DiskVolumeEntry, GpuKind, GpuTelemetryEntry, PowerSource,
    SystemHealthSnapshot,
};
