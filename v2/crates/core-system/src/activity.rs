use crate::telemetry::{CreativeCategory, DetectedCreativeApp};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Timelike};
use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const ACTIVITY_STATE_FILE: &str = "activity-history.json";
const MAX_STORED_DAYS: usize = 14;
const MAX_SAMPLE_DELTA_SECS: u64 = 180;

#[derive(Debug, Error)]
pub enum SystemActivityError {
    #[error("状态存储错误：{0}")]
    State(#[from] core_plugin::StateError),
    #[error("无效的提醒间隔：{0}")]
    InvalidInterval(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestReminderConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_rest_interval")]
    pub interval_minutes: u32,
    #[serde(default)]
    pub last_rest_at: Option<String>,
    #[serde(default)]
    pub continuous_active_seconds: u64,
}

fn default_true() -> bool {
    true
}

fn default_rest_interval() -> u32 {
    45
}

impl Default for RestReminderConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_minutes: default_rest_interval(),
            last_rest_at: None,
            continuous_active_seconds: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppUsageRecord {
    pub app_id: String,
    pub display_name: String,
    pub category: CreativeCategory,
    pub seconds: u64,
    pub sessions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyActivityRecord {
    #[serde(default = "zero_24")]
    pub hourly_design_secs: Vec<u32>,
    #[serde(default = "zero_24")]
    pub hourly_media_secs: Vec<u32>,
    #[serde(default = "zero_24")]
    pub hourly_ai_secs: Vec<u32>,
    #[serde(default)]
    pub app_seconds: BTreeMap<String, AppUsageRecord>,
    #[serde(default)]
    pub last_sample_at: Option<String>,
    #[serde(default)]
    pub last_active_app_ids: Vec<String>,
}

fn zero_24() -> Vec<u32> {
    vec![0; 24]
}

impl Default for DailyActivityRecord {
    fn default() -> Self {
        Self {
            hourly_design_secs: zero_24(),
            hourly_media_secs: zero_24(),
            hourly_ai_secs: zero_24(),
            app_seconds: BTreeMap::new(),
            last_sample_at: None,
            last_active_app_ids: Vec::new(),
        }
    }
}

impl DailyActivityRecord {
    fn ensure_24(&mut self) {
        self.hourly_design_secs.resize(24, 0);
        self.hourly_media_secs.resize(24, 0);
        self.hourly_ai_secs.resize(24, 0);
    }

    pub fn category_totals(&self) -> (u64, u64, u64) {
        let d = self.hourly_design_secs.iter().map(|&v| u64::from(v)).sum();
        let m = self.hourly_media_secs.iter().map(|&v| u64::from(v)).sum();
        let a = self.hourly_ai_secs.iter().map(|&v| u64::from(v)).sum();
        (d, m, a)
    }

    pub fn total_seconds(&self) -> u64 {
        let (d, m, a) = self.category_totals();
        d + m + a
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub rest_reminder: RestReminderConfig,
    #[serde(default)]
    pub days: BTreeMap<String, DailyActivityRecord>,
}

fn default_schema_version() -> u32 {
    1
}

impl Default for ActivityState {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            rest_reminder: RestReminderConfig::default(),
            days: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryTotals {
    pub design_seconds: u64,
    pub media_seconds: u64,
    pub ai_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyDayBar {
    pub date: String,
    pub weekday_label: String,
    pub design_seconds: u64,
    pub media_seconds: u64,
    pub ai_seconds: u64,
    pub total_seconds: u64,
    pub is_today: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyBucket {
    pub hour: u8,
    pub design_minutes: u32,
    pub media_minutes: u32,
    pub ai_minutes: u32,
    pub total_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUsageView {
    pub app_id: String,
    pub display_name: String,
    pub category: CreativeCategory,
    pub seconds: u64,
    pub sessions: u32,
    pub is_running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestReminderStatus {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub continuous_minutes: u32,
    pub remaining_minutes: u32,
    pub should_remind: bool,
    pub last_rest_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityDashboardSnapshot {
    pub today_date: String,
    pub updated_at: String,
    pub today_total_seconds: u64,
    pub daily_average_seconds: u64,
    pub category_totals: CategoryTotals,
    pub weekly_days: Vec<WeeklyDayBar>,
    pub hourly_buckets: Vec<HourlyBucket>,
    pub app_usages: Vec<AppUsageView>,
    pub running_apps: Vec<DetectedCreativeApp>,
    pub rest_reminder: RestReminderStatus,
}

pub fn load_activity_state(
    data_dir: &Path,
) -> Result<(ActivityState, Option<PathBuf>), SystemActivityError> {
    let path = data_dir.join(ACTIVITY_STATE_FILE);
    Ok(load_or_recover(&path)?)
}

pub fn save_activity_state(
    data_dir: &Path,
    state: &ActivityState,
) -> Result<(), SystemActivityError> {
    let path = data_dir.join(ACTIVITY_STATE_FILE);
    Ok(save_state(&path, state)?)
}

pub fn update_rest_settings(
    state: &mut ActivityState,
    enabled: bool,
    interval_minutes: u32,
) -> Result<(), SystemActivityError> {
    if !(10..=180).contains(&interval_minutes) {
        return Err(SystemActivityError::InvalidInterval(
            "休息提醒间隔须在 10 至 180 分钟之间".to_string(),
        ));
    }
    state.rest_reminder.enabled = enabled;
    state.rest_reminder.interval_minutes = interval_minutes;
    Ok(())
}

pub fn record_rest_break(state: &mut ActivityState, now: DateTime<Local>) {
    state.rest_reminder.continuous_active_seconds = 0;
    state.rest_reminder.last_rest_at = Some(now.to_rfc3339());
}

fn prune_old_days(state: &mut ActivityState) {
    while state.days.len() > MAX_STORED_DAYS {
        if let Some(oldest) = state.days.keys().next().cloned() {
            state.days.remove(&oldest);
        } else {
            break;
        }
    }
}

/// Records an observation sample of currently running creative/AI applications.
/// When `toolbox_active` is true and no external creative apps were detected (e.g. inside sandbox or standalone toolbox work),
/// Creative Toolbox itself is counted toward continuous creative session tracking.
pub fn record_activity_sample(
    state: &mut ActivityState,
    running_apps: &[DetectedCreativeApp],
    toolbox_active: bool,
    sample_delta_seconds: u64,
    now: DateTime<Local>,
) {
    let delta = sample_delta_seconds.clamp(1, MAX_SAMPLE_DELTA_SECS);
    let today_key = now.format("%Y-%m-%d").to_string();
    let hour = (now.hour() as usize).min(23);

    let mut effective_apps: Vec<DetectedCreativeApp> = running_apps.to_vec();
    if effective_apps.is_empty() && toolbox_active {
        effective_apps.push(DetectedCreativeApp {
            app_id: "creative-toolbox".to_string(),
            display_name: "创作工具箱".to_string(),
            category: CreativeCategory::Design,
        });
    }

    let day = state.days.entry(today_key).or_default();
    day.ensure_24();

    if effective_apps.is_empty() {
        day.last_active_app_ids.clear();
        day.last_sample_at = Some(now.to_rfc3339());
        prune_old_days(state);
        return;
    }

    let prev_ids: BTreeSet<String> = day.last_active_app_ids.iter().cloned().collect();
    let mut has_design = false;
    let mut has_media = false;
    let mut has_ai = false;

    for app in &effective_apps {
        match app.category {
            CreativeCategory::Design => has_design = true,
            CreativeCategory::Media => has_media = true,
            CreativeCategory::Ai => has_ai = true,
        }
        let rec = day
            .app_seconds
            .entry(app.app_id.clone())
            .or_insert_with(|| AppUsageRecord {
                app_id: app.app_id.clone(),
                display_name: app.display_name.clone(),
                category: app.category,
                seconds: 0,
                sessions: 0,
            });
        rec.display_name = app.display_name.clone();
        rec.category = app.category;
        rec.seconds = rec.seconds.saturating_add(delta);
        if !prev_ids.contains(&app.app_id) {
            rec.sessions = rec.sessions.saturating_add(1);
        }
    }

    // Distribute elapsed wall-clock seconds evenly across active categories so hourly totals never exceed 60 min/hr.
    let active_cats = usize::from(has_design) + usize::from(has_media) + usize::from(has_ai);
    let share = (delta / (active_cats.max(1) as u64)).max(1) as u32;
    let cap_bucket = |slot: &mut u32, add: u32| {
        *slot = slot.saturating_add(add).min(3600);
    };
    if has_design {
        cap_bucket(&mut day.hourly_design_secs[hour], share);
    }
    if has_media {
        cap_bucket(&mut day.hourly_media_secs[hour], share);
    }
    if has_ai {
        cap_bucket(&mut day.hourly_ai_secs[hour], share);
    }

    day.last_active_app_ids = effective_apps.iter().map(|a| a.app_id.clone()).collect();
    day.last_sample_at = Some(now.to_rfc3339());

    state.rest_reminder.continuous_active_seconds = state
        .rest_reminder
        .continuous_active_seconds
        .saturating_add(delta);

    prune_old_days(state);
}

fn chinese_weekday(date: NaiveDate) -> &'static str {
    match date.weekday() {
        chrono::Weekday::Sun => "日",
        chrono::Weekday::Mon => "一",
        chrono::Weekday::Tue => "二",
        chrono::Weekday::Wed => "三",
        chrono::Weekday::Thu => "四",
        chrono::Weekday::Fri => "五",
        chrono::Weekday::Sat => "六",
    }
}

pub fn build_dashboard_snapshot(
    state: &ActivityState,
    running_apps: &[DetectedCreativeApp],
    now: DateTime<Local>,
) -> ActivityDashboardSnapshot {
    let today_date = now.date_naive();
    let today_key = today_date.format("%Y-%m-%d").to_string();
    let today_rec = state.days.get(&today_key).cloned().unwrap_or_default();
    let (d_today, m_today, a_today) = today_rec.category_totals();
    let today_total_seconds = d_today + m_today + a_today;

    // Build Sun..Sat week containing today (authentic macOS Screen Time layout)
    let days_since_sunday = today_date.weekday().num_days_from_sunday() as i64;
    let week_start = today_date - Duration::days(days_since_sunday);
    let mut weekly_days = Vec::with_capacity(7);
    let mut active_day_count = 0u64;
    let mut week_sum = 0u64;

    for offset in 0..7 {
        let d = week_start + Duration::days(offset);
        let key = d.format("%Y-%m-%d").to_string();
        let (ds, ms, as_) = state
            .days
            .get(&key)
            .map(DailyActivityRecord::category_totals)
            .unwrap_or((0, 0, 0));
        let total = ds + ms + as_;
        if total > 0 {
            active_day_count += 1;
            week_sum += total;
        }
        weekly_days.push(WeeklyDayBar {
            date: key,
            weekday_label: chinese_weekday(d).to_string(),
            design_seconds: ds,
            media_seconds: ms,
            ai_seconds: as_,
            total_seconds: total,
            is_today: d == today_date,
        });
    }

    let daily_average_seconds = week_sum.checked_div(active_day_count).unwrap_or(0);

    let mut hourly_buckets = Vec::with_capacity(24);
    for h in 0..24 {
        let ds = today_rec.hourly_design_secs.get(h).copied().unwrap_or(0);
        let ms = today_rec.hourly_media_secs.get(h).copied().unwrap_or(0);
        let as_ = today_rec.hourly_ai_secs.get(h).copied().unwrap_or(0);
        let dm = (ds as f64 / 60.0).ceil() as u32;
        let mm = (ms as f64 / 60.0).ceil() as u32;
        let am = (as_ as f64 / 60.0).ceil() as u32;
        let total = (dm + mm + am).min(60);
        hourly_buckets.push(HourlyBucket {
            hour: h as u8,
            design_minutes: dm.min(60),
            media_minutes: mm.min(60),
            ai_minutes: am.min(60),
            total_minutes: total,
        });
    }

    let running_set: BTreeSet<&str> = running_apps.iter().map(|a| a.app_id.as_str()).collect();
    let mut app_usages: Vec<AppUsageView> = today_rec
        .app_seconds
        .values()
        .map(|rec| AppUsageView {
            app_id: rec.app_id.clone(),
            display_name: rec.display_name.clone(),
            category: rec.category,
            seconds: rec.seconds,
            sessions: rec.sessions,
            is_running: running_set.contains(rec.app_id.as_str()),
        })
        .collect();
    app_usages.sort_by(|a, b| {
        b.seconds
            .cmp(&a.seconds)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    let continuous_minutes = (state.rest_reminder.continuous_active_seconds / 60) as u32;
    let interval = state.rest_reminder.interval_minutes.max(10);
    let remaining_minutes = interval.saturating_sub(continuous_minutes);
    let should_remind = state.rest_reminder.enabled && continuous_minutes >= interval;

    ActivityDashboardSnapshot {
        today_date: today_key,
        updated_at: now.to_rfc3339(),
        today_total_seconds,
        daily_average_seconds,
        category_totals: CategoryTotals {
            design_seconds: d_today,
            media_seconds: m_today,
            ai_seconds: a_today,
        },
        weekly_days,
        hourly_buckets,
        app_usages,
        running_apps: running_apps.to_vec(),
        rest_reminder: RestReminderStatus {
            enabled: state.rest_reminder.enabled,
            interval_minutes: interval,
            continuous_minutes,
            remaining_minutes,
            should_remind,
            last_rest_at: state.rest_reminder.last_rest_at.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use tempfile::tempdir;

    #[test]
    fn samples_activity_triggers_rest_reminder_and_resets_cleanly() {
        let mut state = ActivityState::default();
        update_rest_settings(&mut state, true, 30).unwrap();

        let now = Local.with_ymd_and_hms(2026, 12, 7, 14, 15, 0).unwrap();
        let apps = vec![
            DetectedCreativeApp {
                app_id: "adobe-illustrator".to_string(),
                display_name: "Adobe Illustrator".to_string(),
                category: CreativeCategory::Design,
            },
            DetectedCreativeApp {
                app_id: "antigravity".to_string(),
                display_name: "Antigravity".to_string(),
                category: CreativeCategory::Ai,
            },
        ];

        for _ in 0..10 {
            record_activity_sample(&mut state, &apps, true, 180, now);
        }

        let snap = build_dashboard_snapshot(&state, &apps, now);
        assert_eq!(snap.today_total_seconds, 1800);
        assert_eq!(snap.hourly_buckets[14].total_minutes, 30);
        assert_eq!(snap.app_usages.len(), 2);
        assert_eq!(snap.app_usages[0].sessions, 1);
        assert!(snap.rest_reminder.should_remind);
        assert_eq!(snap.rest_reminder.continuous_minutes, 30);

        record_rest_break(&mut state, now);
        let after = build_dashboard_snapshot(&state, &apps, now);
        assert!(!after.rest_reminder.should_remind);
        assert_eq!(after.rest_reminder.continuous_minutes, 0);
        assert!(after.rest_reminder.last_rest_at.is_some());
    }

    #[test]
    fn persists_and_recovers_corrupt_activity_state() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(ACTIVITY_STATE_FILE);
        std::fs::write(&path, b"{not valid json").unwrap();

        let (mut state, backup) = load_activity_state(dir.path()).unwrap();
        assert!(backup.is_some());
        assert_eq!(state.rest_reminder.interval_minutes, 45);

        update_rest_settings(&mut state, true, 60).unwrap();
        save_activity_state(dir.path(), &state).unwrap();

        let (reloaded, backup2) = load_activity_state(dir.path()).unwrap();
        assert!(backup2.is_none());
        assert_eq!(reloaded.rest_reminder.interval_minutes, 60);
    }
}
