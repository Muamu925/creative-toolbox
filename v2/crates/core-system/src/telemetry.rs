use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    Ac,
    Battery,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargingState {
    Charging,
    Discharging,
    Charged,
    Desktop,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreativeCategory {
    Design,
    Media,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedCreativeApp {
    pub app_id: String,
    pub display_name: String,
    pub category: CreativeCategory,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessUsageEntry {
    pub name: String,
    pub cpu_percent: f32,
    pub memory_mb: u32,
    pub is_creative: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GpuKind {
    Discrete,
    Integrated,
    Unified,
    Virtual,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuTelemetryEntry {
    pub name: String,
    pub vendor: String,
    pub kind: GpuKind,
    #[serde(default)]
    pub usage_percent: Option<u8>,
    #[serde(default)]
    pub vram_total_bytes: Option<u64>,
    #[serde(default)]
    pub vram_used_bytes: Option<u64>,
    #[serde(default)]
    pub temperature_celsius: Option<f64>,
    #[serde(default)]
    pub core_count: Option<u32>,
    #[serde(default)]
    pub driver_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskVolumeEntry {
    pub mount: String,
    #[serde(default)]
    pub label: Option<String>,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: u8,
    #[serde(default)]
    pub is_system: bool,
    #[serde(default)]
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemHealthSnapshot {
    pub platform: String,
    pub collected_at: String,
    #[serde(default)]
    pub chip_name: Option<String>,
    #[serde(default)]
    pub machine_model: Option<String>,
    pub cpu_cores: u32,
    #[serde(default)]
    pub perf_cores: Option<u32>,
    #[serde(default)]
    pub eff_cores: Option<u32>,
    pub load_avg_1m: Option<f64>,
    pub load_avg_5m: Option<f64>,
    pub cpu_usage_percent: Option<u8>,
    #[serde(default)]
    pub gpu_architecture: String,
    #[serde(default)]
    pub gpus: Vec<GpuTelemetryEntry>,
    #[serde(default)]
    pub primary_gpu: Option<GpuTelemetryEntry>,
    pub memory_total_bytes: Option<u64>,
    pub memory_used_bytes: Option<u64>,
    pub memory_available_bytes: Option<u64>,
    pub memory_used_percent: Option<u8>,
    #[serde(default)]
    pub memory_active_bytes: Option<u64>,
    #[serde(default)]
    pub memory_wired_bytes: Option<u64>,
    #[serde(default)]
    pub memory_compressed_bytes: Option<u64>,
    #[serde(default)]
    pub swap_total_bytes: Option<u64>,
    #[serde(default)]
    pub swap_used_bytes: Option<u64>,
    #[serde(default)]
    pub memory_pressure: String,
    pub disk_mount: String,
    pub disk_total_bytes: Option<u64>,
    pub disk_used_bytes: Option<u64>,
    pub disk_available_bytes: Option<u64>,
    pub disk_used_percent: Option<u8>,
    #[serde(default)]
    pub disks: Vec<DiskVolumeEntry>,
    pub battery_percent: Option<u8>,
    pub power_source: PowerSource,
    pub charging_state: ChargingState,
    pub battery_remaining_text: Option<String>,
    #[serde(default)]
    pub battery_cycle_count: Option<u32>,
    #[serde(default)]
    pub battery_health_percent: Option<u8>,
    #[serde(default)]
    pub battery_temp_celsius: Option<f64>,
    #[serde(default)]
    pub adapter_watts: Option<u32>,
    #[serde(default)]
    pub thermal_state: String,
    #[serde(default)]
    pub net_rx_bytes_per_sec: Option<u64>,
    #[serde(default)]
    pub net_tx_bytes_per_sec: Option<u64>,
    #[serde(default)]
    pub top_processes: Vec<ProcessUsageEntry>,
    pub running_creative_apps: Vec<DetectedCreativeApp>,
    pub process_probe_limited: bool,
}

struct AppSignature {
    app_id: &'static str,
    display_name: &'static str,
    category: CreativeCategory,
    patterns: &'static [&'static str],
}

const CREATIVE_SIGNATURES: &[AppSignature] = &[
    AppSignature {
        app_id: "adobe-illustrator",
        display_name: "Adobe Illustrator",
        category: CreativeCategory::Design,
        patterns: &["adobe illustrator", "illustrator.exe", "/illustrator"],
    },
    AppSignature {
        app_id: "adobe-photoshop",
        display_name: "Adobe Photoshop",
        category: CreativeCategory::Design,
        patterns: &["adobe photoshop", "photoshop.exe", "/photoshop"],
    },
    AppSignature {
        app_id: "figma",
        display_name: "Figma",
        category: CreativeCategory::Design,
        patterns: &["figma.app", "figma.exe", "/figma"],
    },
    AppSignature {
        app_id: "sketch",
        display_name: "Sketch",
        category: CreativeCategory::Design,
        patterns: &["sketch.app", "/sketch"],
    },
    AppSignature {
        app_id: "adobe-indesign",
        display_name: "Adobe InDesign",
        category: CreativeCategory::Design,
        patterns: &["adobe indesign", "indesign.exe"],
    },
    AppSignature {
        app_id: "affinity",
        display_name: "Affinity Studio",
        category: CreativeCategory::Design,
        patterns: &["affinity designer", "affinity photo", "affinity publisher"],
    },
    AppSignature {
        app_id: "blender",
        display_name: "Blender",
        category: CreativeCategory::Design,
        patterns: &["blender.app", "blender.exe", "/blender"],
    },
    AppSignature {
        app_id: "cinema-4d",
        display_name: "Cinema 4D",
        category: CreativeCategory::Design,
        patterns: &["cinema 4d", "cinema4d"],
    },
    AppSignature {
        app_id: "touchdesigner",
        display_name: "TouchDesigner",
        category: CreativeCategory::Design,
        patterns: &["touchdesigner"],
    },
    AppSignature {
        app_id: "jianying",
        display_name: "剪映专业版",
        category: CreativeCategory::Media,
        patterns: &["jianyingpro", "capcut", "剪映"],
    },
    AppSignature {
        app_id: "adobe-premiere",
        display_name: "Adobe Premiere Pro",
        category: CreativeCategory::Media,
        patterns: &["premiere pro", "adobe premiere"],
    },
    AppSignature {
        app_id: "adobe-after-effects",
        display_name: "Adobe After Effects",
        category: CreativeCategory::Media,
        patterns: &["after effects", "afterfx"],
    },
    AppSignature {
        app_id: "davinci-resolve",
        display_name: "DaVinci Resolve",
        category: CreativeCategory::Media,
        patterns: &["davinci resolve", "resolve.app", "resolve.exe"],
    },
    AppSignature {
        app_id: "losslesscut",
        display_name: "LosslessCut",
        category: CreativeCategory::Media,
        patterns: &["losslesscut"],
    },
    AppSignature {
        app_id: "codex",
        display_name: "Codex",
        category: CreativeCategory::Ai,
        patterns: &["codex.app", "codex.exe", "/codex"],
    },
    AppSignature {
        app_id: "antigravity",
        display_name: "Antigravity",
        category: CreativeCategory::Ai,
        patterns: &["antigravity.app", "antigravity.exe", "/antigravity"],
    },
    AppSignature {
        app_id: "cursor",
        display_name: "Cursor",
        category: CreativeCategory::Ai,
        patterns: &["cursor.app", "cursor.exe"],
    },
    AppSignature {
        app_id: "claude",
        display_name: "Claude",
        category: CreativeCategory::Ai,
        patterns: &["claude.app", "claude.exe"],
    },
    AppSignature {
        app_id: "chatgpt",
        display_name: "ChatGPT",
        category: CreativeCategory::Ai,
        patterns: &["chatgpt.app", "chatgpt.exe"],
    },
    #[cfg(not(target_os = "windows"))]
    AppSignature {
        app_id: "cc-switch",
        display_name: "CC Switch",
        category: CreativeCategory::Ai,
        patterns: &["cc switch", "cc-switch"],
    },
    #[cfg(not(target_os = "windows"))]
    AppSignature {
        app_id: "cockpit-tools",
        display_name: "Cockpit Tools",
        category: CreativeCategory::Ai,
        patterns: &["cockpit tools", "cockpit-tools"],
    },
];

pub fn match_creative_processes(lines: &[String]) -> Vec<DetectedCreativeApp> {
    let mut found: BTreeMap<&'static str, DetectedCreativeApp> = BTreeMap::new();
    for raw in lines {
        let lower = raw.to_ascii_lowercase();
        if lower.contains("helper") || lower.contains("crashpad") || lower.contains("renderer") {
            continue;
        }
        for sig in CREATIVE_SIGNATURES {
            if sig.patterns.iter().any(|p| lower.contains(p)) {
                found
                    .entry(sig.app_id)
                    .or_insert_with(|| DetectedCreativeApp {
                        app_id: sig.app_id.to_string(),
                        display_name: sig.display_name.to_string(),
                        category: sig.category,
                    });
            }
        }
    }
    found.into_values().collect()
}

pub fn parse_loadavg_output(raw: &str) -> (Option<f64>, Option<f64>) {
    let cleaned = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let mut nums = cleaned
        .split_whitespace()
        .filter_map(|tok| tok.parse::<f64>().ok());
    (nums.next(), nums.next())
}

pub fn parse_vm_stat_output(raw: &str, total_mem_bytes: Option<u64>) -> (Option<u64>, Option<u64>) {
    let mut page_size: u64 = 4096;
    let mut active: u64 = 0;
    let mut wired: u64 = 0;
    let mut compressed: u64 = 0;
    let mut free_pages: u64 = 0;
    let mut inactive: u64 = 0;
    let mut speculative: u64 = 0;

    for line in raw.lines() {
        if let Some(rest) = line.split("page size of ").nth(1) {
            if let Some(num) = rest.split_whitespace().next() {
                if let Ok(parsed) = num.parse::<u64>() {
                    page_size = parsed;
                }
            }
            continue;
        }
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let count = val.trim().trim_end_matches('.').parse::<u64>().unwrap_or(0);
        match key.trim() {
            "Pages active" => active = count,
            "Pages wired down" => wired = count,
            "Pages occupied by compressor" => compressed = count,
            "Pages free" => free_pages = count,
            "Pages inactive" => inactive = count,
            "Pages speculative" => speculative = count,
            _ => {}
        }
    }

    let used_pages = active.saturating_add(wired).saturating_add(compressed);
    if used_pages == 0 && free_pages == 0 {
        return (None, None);
    }
    let used_bytes = used_pages.saturating_mul(page_size);
    let avail_bytes = if let Some(total) = total_mem_bytes {
        total.saturating_sub(used_bytes)
    } else {
        free_pages
            .saturating_add(inactive)
            .saturating_add(speculative)
            .saturating_mul(page_size)
    };
    (Some(used_bytes), Some(avail_bytes))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDiskUsage {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: u8,
}

pub fn parse_df_pk_output(raw: &str) -> Option<ParsedDiskUsage> {
    let data_line = raw.lines().nth(1)?;
    let cols: Vec<&str> = data_line.split_whitespace().collect();
    if cols.len() < 5 {
        return None;
    }
    let total_k = cols[1].parse::<u64>().ok()?;
    let used_k = cols[2].parse::<u64>().ok()?;
    let avail_k = cols[3].parse::<u64>().ok()?;
    let total_bytes = total_k.saturating_mul(1024);
    let used_bytes = used_k.saturating_mul(1024);
    let available_bytes = avail_k.saturating_mul(1024);
    let used_percent = if total_bytes > 0 {
        ((used_bytes as f64 / total_bytes as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8
    } else {
        0
    };
    Some(ParsedDiskUsage {
        total_bytes,
        used_bytes,
        available_bytes,
        used_percent,
    })
}

pub fn parse_macos_df_volumes(raw: &str) -> Vec<DiskVolumeEntry> {
    let mut volumes: Vec<DiskVolumeEntry> = Vec::new();
    let mut seen_mounts: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for line in raw.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 6 {
            continue;
        }
        let fs = cols[0];
        if !fs.starts_with("/dev/") {
            continue;
        }
        let Ok(total_k) = cols[1].parse::<u64>() else {
            continue;
        };
        let Ok(used_k) = cols[2].parse::<u64>() else {
            continue;
        };
        let Ok(avail_k) = cols[3].parse::<u64>() else {
            continue;
        };
        // Mount point may contain spaces (everything from column 5 onward).
        let mount = cols[5..].join(" ");
        let is_system = mount == "/System/Volumes/Data" || mount == "/";
        let is_external = mount.starts_with("/Volumes/");
        if !is_system && !is_external {
            continue;
        }
        let lower_mount = mount.to_ascii_lowercase();
        if lower_mount.contains("timemachine")
            || lower_mount.contains("recovery")
            || lower_mount.contains("simulator")
        {
            continue;
        }
        let total_bytes = total_k.saturating_mul(1024);
        if total_bytes < 512 * 1024 * 1024 {
            // Skip tiny mounted installer DMGs / boot partitions (< 512 MB)
            continue;
        }
        let canonical_key = if mount == "/System/Volumes/Data" {
            "/System/Volumes/Data".to_string()
        } else {
            mount.clone()
        };
        if !seen_mounts.insert(canonical_key) {
            continue;
        }
        let used_bytes = used_k.saturating_mul(1024);
        let available_bytes = avail_k.saturating_mul(1024);
        let used_percent = if total_bytes > 0 {
            ((used_bytes as f64 / total_bytes as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8
        } else {
            0
        };
        let label = if is_system {
            Some("系统盘".to_string())
        } else {
            mount
                .strip_prefix("/Volumes/")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
        };
        volumes.push(DiskVolumeEntry {
            mount,
            label,
            total_bytes,
            used_bytes,
            available_bytes,
            used_percent,
            is_system,
            removable: is_external,
        });
    }

    // Prefer /System/Volumes/Data over / when both exist on APFS macOS
    if volumes.iter().any(|v| v.mount == "/System/Volumes/Data") {
        volumes.retain(|v| v.mount != "/");
    }
    volumes.sort_by(|a, b| {
        b.is_system
            .cmp(&a.is_system)
            .then_with(|| a.mount.cmp(&b.mount))
    });
    volumes
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedBatteryInfo {
    pub battery_percent: Option<u8>,
    pub power_source: PowerSource,
    pub charging_state: ChargingState,
    pub remaining_text: Option<String>,
}

pub fn parse_pmset_output(raw: &str) -> ParsedBatteryInfo {
    let lower = raw.to_ascii_lowercase();
    let power_source = if lower.contains("ac power") {
        PowerSource::Ac
    } else if lower.contains("battery power") {
        PowerSource::Battery
    } else {
        PowerSource::Unknown
    };

    let mut battery_percent: Option<u8> = None;
    let mut charging_state = match power_source {
        PowerSource::Ac => ChargingState::Desktop,
        PowerSource::Battery => ChargingState::Discharging,
        PowerSource::Unknown => ChargingState::Unknown,
    };
    let mut remaining_text: Option<String> = None;

    for line in raw.lines().skip(1) {
        if !line.contains('%') {
            continue;
        }
        for tok in line.split_whitespace() {
            if let Some(num_str) = tok.trim_end_matches(';').strip_suffix('%') {
                if let Ok(pct) = num_str.parse::<u8>() {
                    battery_percent = Some(pct.min(100));
                    break;
                }
            }
        }
        let ll = line.to_ascii_lowercase();
        if ll.contains("discharging") {
            charging_state = ChargingState::Discharging;
        } else if ll.contains("finishing charge") || ll.contains("charging") {
            charging_state = ChargingState::Charging;
        } else if ll.contains("charged") {
            charging_state = ChargingState::Charged;
        }

        // Extract remaining duration like "3:42 remaining"
        let parts: Vec<&str> = line.split(';').collect();
        if let Some(last) = parts.last() {
            let trimmed = last.trim();
            if let Some(time_tok) = trimmed.split_whitespace().next() {
                if time_tok.contains(':') && time_tok != "0:00" && !trimmed.contains("no estimate")
                {
                    remaining_text = Some(time_tok.to_string());
                }
            }
        }
        break;
    }

    ParsedBatteryInfo {
        battery_percent,
        power_source,
        charging_state,
        remaining_text,
    }
}

fn run_stdout(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(std::process::Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn probe_running_creative_apps() -> (Vec<DetectedCreativeApp>, bool) {
    #[cfg(target_os = "macos")]
    {
        if let Some(out) = run_stdout("ps", &["-eo", "comm"]) {
            let lines: Vec<String> = out.lines().map(ToString::to_string).collect();
            return (match_creative_processes(&lines), false);
        }
        (Vec::new(), true)
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(names) = win_native::enumerate_process_names() {
            return (match_creative_processes(&names), false);
        }
        if let Some(out) = run_stdout("tasklist", &["/FO", "CSV", "/NH"]) {
            let lines: Vec<String> = out.lines().map(ToString::to_string).collect();
            return (match_creative_processes(&lines), false);
        }
        (Vec::new(), true)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(out) = run_stdout("ps", &["-eo", "comm"]) {
            let lines: Vec<String> = out.lines().map(ToString::to_string).collect();
            return (match_creative_processes(&lines), false);
        }
        (Vec::new(), true)
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Default)]
struct DetailedMemoryBreakdown {
    active_bytes: Option<u64>,
    wired_bytes: Option<u64>,
    compressed_bytes: Option<u64>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_vm_stat_breakdown(output: &str) -> DetailedMemoryBreakdown {
    let mut page_size: u64 = 16384;
    let mut active_pages: Option<u64> = None;
    let mut wired_pages: Option<u64> = None;
    let mut compressed_pages: Option<u64> = None;

    for line in output.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("page size of") {
            for tok in line.split_whitespace() {
                if let Ok(n) = tok.parse::<u64>() {
                    if n >= 4096 {
                        page_size = n;
                        break;
                    }
                }
            }
            continue;
        }
        let Some((label, value_part)) = line.split_once(':') else {
            continue;
        };
        let Some(pages) = value_part.trim().trim_end_matches('.').parse::<u64>().ok() else {
            continue;
        };
        let label_lower = label.trim().to_ascii_lowercase();
        if label_lower == "pages active" {
            active_pages = Some(pages);
        } else if label_lower == "pages wired down" {
            wired_pages = Some(pages);
        } else if label_lower == "pages occupied by compressor" {
            compressed_pages = Some(pages);
        }
    }

    DetailedMemoryBreakdown {
        active_bytes: active_pages.map(|p| p.saturating_mul(page_size)),
        wired_bytes: wired_pages.map(|p| p.saturating_mul(page_size)),
        compressed_bytes: compressed_pages.map(|p| p.saturating_mul(page_size)),
    }
}

fn parse_size_token_bytes(token: &str) -> Option<u64> {
    let cleaned = token.trim().trim_end_matches([',', ';']);
    if cleaned.is_empty() {
        return None;
    }
    let last = cleaned.chars().last()?;
    let (num_str, mult): (&str, f64) = match last.to_ascii_uppercase() {
        'K' => (&cleaned[..cleaned.len() - 1], 1024.0),
        'M' => (&cleaned[..cleaned.len() - 1], 1024.0 * 1024.0),
        'G' => (&cleaned[..cleaned.len() - 1], 1024.0 * 1024.0 * 1024.0),
        'T' => (
            &cleaned[..cleaned.len() - 1],
            1024.0 * 1024.0 * 1024.0 * 1024.0,
        ),
        _ => (cleaned, 1.0),
    };
    let val = num_str.parse::<f64>().ok()?;
    Some((val * mult).round().max(0.0) as u64)
}

pub fn parse_swapusage_output(output: &str) -> (Option<u64>, Option<u64>) {
    let mut total = None;
    let mut used = None;
    let tokens: Vec<&str> = output.split_whitespace().collect();
    for i in 0..tokens.len() {
        if tokens[i] == "total" && i + 2 < tokens.len() && tokens[i + 1] == "=" {
            total = parse_size_token_bytes(tokens[i + 2]);
        } else if tokens[i] == "used" && i + 2 < tokens.len() && tokens[i + 1] == "=" {
            used = parse_size_token_bytes(tokens[i + 2]);
        }
    }
    (total, used)
}

#[derive(Debug, Default, PartialEq)]
pub struct ParsedBatteryDetails {
    pub cycle_count: Option<u32>,
    pub health_percent: Option<u8>,
    pub temp_celsius: Option<f64>,
    pub adapter_watts: Option<u32>,
}

pub fn parse_ioreg_battery_output(output: &str) -> ParsedBatteryDetails {
    let mut details = ParsedBatteryDetails::default();
    let mut design_cap: Option<u64> = None;
    let mut max_cap: Option<u64> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        let extract_u64 = |key: &str| -> Option<u64> {
            let needle = format!("\"{key}\" =");
            let pos = trimmed.find(&needle)?;
            let rest = trimmed[pos + needle.len()..].trim();
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<u64>().ok()
        };

        if details.cycle_count.is_none() && trimmed.starts_with("\"CycleCount\" =") {
            details.cycle_count = extract_u64("CycleCount").map(|v| v as u32);
        } else if design_cap.is_none() && trimmed.starts_with("\"DesignCapacity\" =") {
            design_cap = extract_u64("DesignCapacity");
        } else if trimmed.starts_with("\"AppleRawMaxCapacity\" =")
            || trimmed.starts_with("\"NominalChargeCapacity\" =")
        {
            if max_cap.is_none() {
                max_cap = extract_u64("AppleRawMaxCapacity")
                    .or_else(|| extract_u64("NominalChargeCapacity"));
            }
        } else if details.temp_celsius.is_none() && trimmed.starts_with("\"Temperature\" =") {
            if let Some(raw) = extract_u64("Temperature") {
                // AppleSmartBattery reports Temperature in 0.01 Kelvin (e.g. 3035 = 30.35°C) or deci-Kelvin
                let c = if raw > 20000 {
                    (raw as f64 / 100.0) - 273.15
                } else if raw > 1000 {
                    raw as f64 / 100.0
                } else {
                    raw as f64 / 10.0
                };
                if (5.0..95.0).contains(&c) {
                    details.temp_celsius = Some((c * 10.0).round() / 10.0);
                }
            }
        } else if details.adapter_watts.is_none() && trimmed.contains("\"Watts\"=") {
            if let Some(pos) = trimmed.find("\"Watts\"=") {
                let rest = &trimmed[pos + 8..];
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(w) = digits.parse::<u32>() {
                    if w > 0 && w <= 300 {
                        details.adapter_watts = Some(w);
                    }
                }
            }
        }
    }

    if let (Some(max_c), Some(des_c)) = (max_cap, design_cap) {
        if des_c > 0 {
            let pct = ((max_c as f64 / des_c as f64) * 100.0)
                .round()
                .clamp(1.0, 100.0) as u8;
            details.health_percent = Some(pct);
        }
    }
    details
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_thermal_state(output: &str) -> String {
    let lower = output.to_ascii_lowercase();
    if let Some(pos) = lower.find("cpu_speed_limit") {
        let rest = &lower[pos..];
        if let Some(eq) = rest.find('=') {
            let digits: String = rest[eq + 1..]
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(limit) = digits.parse::<u32>() {
                if limit < 85 {
                    return "throttled".to_string();
                } else if limit < 100 {
                    return "elevated".to_string();
                }
            }
        }
    }
    "normal".to_string()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn sample_network_rates_macos() -> (Option<u64>, Option<u64>) {
    static PREV: OnceLock<Mutex<Option<(Instant, u64, u64)>>> = OnceLock::new();
    let Some(output) = run_stdout("netstat", &["-ibn"]) else {
        return (None, None);
    };
    let mut total_rx: u64 = 0;
    let mut total_tx: u64 = 0;
    for line in output.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }
        let iface = cols[0];
        if !iface.starts_with("en") || !cols[2].starts_with("<Link#") {
            continue;
        }
        // Columns on macOS `netstat -ibn` with `<Link#>`:
        // Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes
        if let (Some(ib), Some(ob)) = (
            cols.get(cols.len().saturating_sub(5))
                .and_then(|s| s.parse::<u64>().ok()),
            cols.get(cols.len().saturating_sub(2))
                .and_then(|s| s.parse::<u64>().ok()),
        ) {
            total_rx = total_rx.saturating_add(ib);
            total_tx = total_tx.saturating_add(ob);
        }
    }

    let now = Instant::now();
    let lock_cell = PREV.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = lock_cell.lock() else {
        return (None, None);
    };
    let rates = if let Some((prev_t, prev_rx, prev_tx)) = *guard {
        let dt = now.duration_since(prev_t).as_secs_f64();
        if dt >= 0.4 {
            let rx = (total_rx.saturating_sub(prev_rx) as f64 / dt).round() as u64;
            let tx = (total_tx.saturating_sub(prev_tx) as f64 / dt).round() as u64;
            (Some(rx), Some(tx))
        } else {
            (Some(0), Some(0))
        }
    } else {
        (Some(0), Some(0))
    };
    *guard = Some((now, total_rx, total_tx));
    rates
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn probe_top_processes_macos() -> Vec<ProcessUsageEntry> {
    let Some(output) = run_stdout("ps", &["-Arcwwwxo", "%cpu,rss,comm"]) else {
        return Vec::new();
    };
    let mut agg: BTreeMap<String, (f32, u64, bool)> = BTreeMap::new();
    for line in output.lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(3, char::is_whitespace);
        let Some(cpu_s) = parts.next() else { continue };
        let rest1 = parts.next().unwrap_or("").trim_start();
        let rest2 = parts.next().unwrap_or("").trim_start();
        let (rss_s, comm) = if rest2.is_empty() {
            continue;
        } else if rest1.chars().all(|c| c.is_ascii_digit()) {
            (rest1, rest2)
        } else {
            let mut sub = trimmed.split_whitespace();
            let _ = sub.next();
            let Some(r) = sub.next() else { continue };
            let name_start = trimmed.find(r).map(|p| p + r.len()).unwrap_or(0);
            (r, trimmed[name_start..].trim())
        };
        let cpu = cpu_s.parse::<f32>().unwrap_or(0.0);
        let rss_kb = rss_s.parse::<u64>().unwrap_or(0);
        if comm.is_empty() || (cpu < 0.2 && rss_kb < 64 * 1024) {
            continue;
        }
        let base_name = comm.rsplit('/').next().unwrap_or(comm).to_string();
        let lower = comm.to_ascii_lowercase();
        let is_creative = CREATIVE_SIGNATURES
            .iter()
            .any(|sig| sig.patterns.iter().any(|p| lower.contains(p)));
        let entry = agg.entry(base_name).or_insert((0.0, 0, is_creative));
        entry.0 += cpu;
        entry.1 = entry.1.saturating_add(rss_kb);
        entry.2 |= is_creative;
    }

    let mut list: Vec<ProcessUsageEntry> = agg
        .into_iter()
        .map(|(name, (cpu, rss_kb, is_creative))| ProcessUsageEntry {
            name,
            cpu_percent: (cpu * 10.0).round() / 10.0,
            memory_mb: (rss_kb / 1024) as u32,
            is_creative,
        })
        .collect();

    list.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.memory_mb.cmp(&a.memory_mb))
    });
    list.truncate(5);
    list
}

fn compute_memory_pressure(mem_pct: Option<u8>, swap_used_bytes: Option<u64>) -> String {
    let pct = mem_pct.unwrap_or(0);
    let swap_gb = swap_used_bytes.unwrap_or(0) as f64 / (1024.0 * 1024.0 * 1024.0);
    if pct >= 88 || swap_gb >= 4.0 {
        "critical".to_string()
    } else if pct >= 74 || swap_gb >= 1.5 {
        "warn".to_string()
    } else {
        "normal".to_string()
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Default, Clone, Deserialize)]
pub(crate) struct RawWindowsGpu {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub vram_bytes: Option<u64>,
    #[serde(default)]
    pub adapter_ram_bytes: Option<u64>,
    #[serde(default)]
    pub driver_version: Option<String>,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RawWindowsDisk {
    #[serde(default)]
    pub mount: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub free_bytes: u64,
    #[serde(default)]
    pub is_system: bool,
    #[serde(default)]
    pub removable: bool,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RawWindowsTelemetry {
    #[serde(default)]
    pub cpu_name: Option<String>,
    #[serde(default)]
    pub cpu_percent: Option<f64>,
    #[serde(default)]
    pub mem_total_kb: Option<u64>,
    #[serde(default)]
    pub mem_free_kb: Option<u64>,
    #[serde(default)]
    pub swap_total_mb: Option<u64>,
    #[serde(default)]
    pub swap_used_mb: Option<u64>,
    #[serde(default)]
    pub disk_mount: Option<String>,
    #[serde(default)]
    pub disk_total_bytes: Option<u64>,
    #[serde(default)]
    pub disk_free_bytes: Option<u64>,
    #[serde(default)]
    pub disks: Vec<RawWindowsDisk>,
    #[serde(default)]
    pub battery_percent: Option<u8>,
    #[serde(default)]
    pub battery_status: Option<u16>,
    #[serde(default)]
    pub net_rx_bytes: Option<u64>,
    #[serde(default)]
    pub net_tx_bytes: Option<u64>,
    #[serde(default)]
    pub gpus: Vec<RawWindowsGpu>,
    #[serde(default)]
    pub top_processes: Vec<RawWindowsProcess>,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RawWindowsProcess {
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub cpu_percent: f32,
    #[serde(default)]
    pub cpu_ms: Option<f64>,
    #[serde(default)]
    pub memory_mb: u32,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct WindowsTelemetryDeltaTracker {
    prev_net: Option<(f64, u64, u64)>,
    prev_procs: Option<(f64, HashMap<u32, f64>)>,
    prev_cpu_times: Option<(u64, u64, u64)>,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
impl WindowsTelemetryDeltaTracker {
    pub fn sample_cpu_percent(&mut self, idle: u64, kernel: u64, user: u64) -> Option<u8> {
        let out = if let Some((prev_idle, prev_kernel, prev_user)) = self.prev_cpu_times {
            let d_idle = idle.saturating_sub(prev_idle);
            let d_kernel = kernel.saturating_sub(prev_kernel);
            let d_user = user.saturating_sub(prev_user);
            // Note: on Windows GetSystemTimes, kernel time includes idle time.
            let total = d_kernel.saturating_add(d_user);
            if total > 0 {
                let busy = total.saturating_sub(d_idle);
                let pct = ((busy as f64 / total as f64) * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u8;
                Some(pct)
            } else {
                None
            }
        } else {
            None
        };
        self.prev_cpu_times = Some((idle, kernel, user));
        out
    }
    pub fn sample_network_rates(
        &mut self,
        now_secs: f64,
        rx_total: Option<u64>,
        tx_total: Option<u64>,
    ) -> (Option<u64>, Option<u64>) {
        let (Some(rx), Some(tx)) = (rx_total, tx_total) else {
            return (None, None);
        };
        let rates = if let Some((prev_t, prev_rx, prev_tx)) = self.prev_net {
            let dt = now_secs - prev_t;
            if dt >= 0.4 {
                let rx_rate = (rx.saturating_sub(prev_rx) as f64 / dt).round() as u64;
                let tx_rate = (tx.saturating_sub(prev_tx) as f64 / dt).round() as u64;
                (Some(rx_rate), Some(tx_rate))
            } else {
                (Some(0), Some(0))
            }
        } else {
            (Some(0), Some(0))
        };
        self.prev_net = Some((now_secs, rx, tx));
        rates
    }

    pub fn sample_process_cpu_percents(
        &mut self,
        now_secs: f64,
        cpu_cores: u32,
        procs: &[RawWindowsProcess],
    ) -> HashMap<u32, f32> {
        let mut current: HashMap<u32, f64> = HashMap::new();
        for p in procs {
            if let (Some(pid), Some(ms)) = (p.pid, p.cpu_ms) {
                if ms >= 0.0 {
                    current.insert(pid, ms);
                }
            }
        }
        let mut percents: HashMap<u32, f32> = HashMap::new();
        if let Some((prev_t, prev_map)) = &self.prev_procs {
            let dt_ms = (now_secs - *prev_t) * 1000.0;
            if dt_ms >= 200.0 {
                let denom = dt_ms * (cpu_cores.max(1) as f64);
                for (pid, &cur_ms) in &current {
                    if let Some(&prev_ms) = prev_map.get(pid) {
                        if cur_ms >= prev_ms {
                            let pct = (((cur_ms - prev_ms) / denom) * 100.0).clamp(0.0, 100.0);
                            percents.insert(*pid, ((pct * 10.0).round() / 10.0) as f32);
                        }
                    }
                }
            }
        }
        self.prev_procs = Some((now_secs, current));
        percents
    }
}

pub fn infer_gpu_vendor(name: &str, raw_vendor: Option<&str>) -> String {
    let combined = format!("{} {}", raw_vendor.unwrap_or_default(), name).to_ascii_lowercase();
    if combined.contains("nvidia") || combined.contains("geforce") || combined.contains("quadro") {
        "NVIDIA".to_string()
    } else if combined.contains("amd")
        || combined.contains("advanced micro devices")
        || combined.contains("radeon")
        || combined.contains("ati ")
    {
        "AMD".to_string()
    } else if combined.contains("intel") || combined.contains("iris") || combined.contains("arc ") {
        "Intel".to_string()
    } else if combined.contains("apple") {
        "Apple".to_string()
    } else if combined.contains("qualcomm") || combined.contains("adreno") {
        "Qualcomm".to_string()
    } else if combined.contains("microsoft")
        || combined.contains("parsec")
        || combined.contains("oray")
        || combined.contains("vmware")
        || combined.contains("virtual")
    {
        "Virtual".to_string()
    } else {
        raw_vendor
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Unknown")
            .to_string()
    }
}

pub fn classify_gpu_kind(name: &str, vendor: &str, vram_bytes: Option<u64>) -> GpuKind {
    let lower = name.to_ascii_lowercase();
    let vendor_lower = vendor.to_ascii_lowercase();

    const VIRTUAL_MARKERS: &[&str] = &[
        "microsoft basic display",
        "microsoft remote display",
        "parsec virtual",
        "orayidd",
        "virtual desktop",
        "meta virtual",
        "citrix indirect",
        "luminoncore",
        "rdpudd",
        "vmware",
        "virtualbox",
        "hyper-v",
        "qxl",
        "iddcx",
        "dummy display",
    ];
    if VIRTUAL_MARKERS.iter().any(|m| lower.contains(m)) || vendor_lower == "virtual" {
        return GpuKind::Virtual;
    }

    if vendor_lower == "apple" || lower.starts_with("apple m") {
        return GpuKind::Unified;
    }

    if vendor_lower == "nvidia"
        || lower.contains("nvidia")
        || lower.contains("geforce")
        || lower.contains("rtx ")
        || lower.contains("gtx ")
        || lower.contains("quadro")
        || lower.contains("tesla")
        || lower.contains("titan")
    {
        return GpuKind::Discrete;
    }

    // Explicit AMD discrete families vs Ryzen APU integrated graphics ("AMD Radeon(TM) Graphics")
    if lower.contains("radeon rx")
        || lower.contains("radeon pro")
        || lower.contains("radeon vii")
        || lower.contains("radeon r9")
        || lower.contains("radeon r7")
        || lower.contains("firepro")
        || lower.contains("instinct")
    {
        return GpuKind::Discrete;
    }

    // Intel Arc discrete GPUs (A-series / B-series / Pro) vs Arc iGPU ("Intel(R) Arc(TM) Graphics")
    if lower.contains("arc a")
        || lower.contains("arc(tm) a")
        || lower.contains("arc b")
        || lower.contains("arc(tm) b")
        || lower.contains("arc pro")
        || lower.contains("iris xe max")
    {
        return GpuKind::Discrete;
    }

    // Explicit integrated GPU patterns
    if lower.contains("uhd graphics")
        || lower.contains("hd graphics")
        || lower.contains("iris xe")
        || lower.contains("iris plus")
        || lower.contains("intel(r) graphics")
        || lower.contains("arc(tm) graphics")
        || lower.contains("radeon(tm) graphics")
        || lower.contains("radeon graphics")
        || lower.contains("vega ")
        || lower.contains("680m")
        || lower.contains("780m")
        || lower.contains("890m")
        || lower.contains("adreno")
    {
        return GpuKind::Integrated;
    }

    // Fallback heuristic: >= 4 GiB dedicated VRAM is typically a discrete GPU
    if let Some(bytes) = vram_bytes {
        if bytes >= 4 * 1024 * 1024 * 1024 {
            return GpuKind::Discrete;
        }
        if bytes > 0 && bytes <= 2 * 1024 * 1024 * 1024 {
            return GpuKind::Integrated;
        }
    }

    GpuKind::Unknown
}

fn normalize_gpu_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub fn parse_nvidia_smi_csv(raw: &str) -> Vec<GpuTelemetryEntry> {
    let mut entries = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        if cols.len() < 5 {
            continue;
        }
        let name = cols[0].to_string();
        if name.is_empty() {
            continue;
        }
        let usage_percent = cols[1]
            .parse::<f64>()
            .ok()
            .map(|v| v.round().clamp(0.0, 100.0) as u8);
        let vram_total_bytes = cols[2]
            .parse::<f64>()
            .ok()
            .filter(|v| *v > 0.0)
            .map(|mib| (mib * 1024.0 * 1024.0).round() as u64);
        let vram_used_bytes = cols[3]
            .parse::<f64>()
            .ok()
            .filter(|v| *v >= 0.0)
            .map(|mib| (mib * 1024.0 * 1024.0).round() as u64);
        let temperature_celsius = cols[4]
            .parse::<f64>()
            .ok()
            .filter(|t| (0.0..130.0).contains(t))
            .map(|t| (t * 10.0).round() / 10.0);
        let driver_version = cols
            .get(5)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("[n/a]"))
            .map(ToString::to_string);

        let vendor = infer_gpu_vendor(&name, Some("NVIDIA"));
        let kind = classify_gpu_kind(&name, &vendor, vram_total_bytes);
        entries.push(GpuTelemetryEntry {
            name,
            vendor,
            kind,
            usage_percent,
            vram_total_bytes,
            vram_used_bytes,
            temperature_celsius,
            core_count: None,
            driver_version,
        });
    }
    entries
}

pub fn summarize_gpu_topology(
    mut gpus: Vec<GpuTelemetryEntry>,
) -> (String, Vec<GpuTelemetryEntry>, Option<GpuTelemetryEntry>) {
    let rank = |kind: GpuKind| -> u8 {
        match kind {
            GpuKind::Discrete => 0,
            GpuKind::Unified => 1,
            GpuKind::Integrated => 2,
            GpuKind::Unknown => 3,
            GpuKind::Virtual => 4,
        }
    };

    gpus.sort_by(|a, b| {
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| {
                b.vram_total_bytes
                    .unwrap_or(0)
                    .cmp(&a.vram_total_bytes.unwrap_or(0))
            })
            .then_with(|| {
                b.usage_percent
                    .unwrap_or(0)
                    .cmp(&a.usage_percent.unwrap_or(0))
            })
            .then_with(|| a.name.cmp(&b.name))
    });

    let has_discrete = gpus.iter().any(|g| g.kind == GpuKind::Discrete);
    let has_integrated = gpus.iter().any(|g| g.kind == GpuKind::Integrated);
    let has_unified = gpus.iter().any(|g| g.kind == GpuKind::Unified);

    let architecture = if has_unified && !has_discrete {
        "unified"
    } else if has_discrete && has_integrated {
        "hybrid"
    } else if has_discrete {
        "discrete"
    } else if has_integrated {
        "integrated"
    } else {
        "unknown"
    }
    .to_string();

    let primary = gpus
        .iter()
        .find(|g| g.kind != GpuKind::Virtual)
        .or_else(|| gpus.first())
        .cloned();

    (architecture, gpus, primary)
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn merge_windows_gpus(
    raw_gpus: Vec<RawWindowsGpu>,
    nvidia_gpus: Vec<GpuTelemetryEntry>,
) -> (String, Vec<GpuTelemetryEntry>, Option<GpuTelemetryEntry>) {
    // Win32_VideoController.AdapterRAM is a 32-bit uint that saturates around 4 GiB (4293918720).
    // Only trust AdapterRAM as a fallback when 64-bit qwMemorySize is unavailable AND value < 4 GiB cap.
    const WMI_UINT32_CAP_THRESHOLD: u64 = 4_290_000_000;

    let mut by_key: BTreeMap<String, GpuTelemetryEntry> = BTreeMap::new();

    for raw in raw_gpus {
        let name = raw.name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        let vram_total_bytes = raw.vram_bytes.filter(|b| *b > 0).or_else(|| {
            raw.adapter_ram_bytes
                .filter(|b| *b > 0 && *b < WMI_UINT32_CAP_THRESHOLD)
        });
        let vendor = infer_gpu_vendor(&name, raw.vendor.as_deref());
        let kind = classify_gpu_kind(&name, &vendor, vram_total_bytes);
        let key = normalize_gpu_key(&name);
        let driver = raw
            .driver_version
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        by_key
            .entry(key)
            .and_modify(|existing| {
                if existing.vram_total_bytes.unwrap_or(0) < vram_total_bytes.unwrap_or(0) {
                    existing.vram_total_bytes = vram_total_bytes;
                }
                if existing.driver_version.is_none() {
                    existing.driver_version = driver.clone();
                }
                if existing.kind == GpuKind::Unknown && kind != GpuKind::Unknown {
                    existing.kind = kind;
                }
            })
            .or_insert(GpuTelemetryEntry {
                name,
                vendor,
                kind,
                usage_percent: None,
                vram_total_bytes,
                vram_used_bytes: None,
                temperature_celsius: None,
                core_count: None,
                driver_version: driver,
            });
    }

    for nv in nvidia_gpus {
        let nv_key = normalize_gpu_key(&nv.name);
        // Match exact key or substring (e.g. "NVIDIA GeForce RTX 5090" vs "GeForce RTX 5090")
        let matched_key = if by_key.contains_key(&nv_key) {
            Some(nv_key.clone())
        } else {
            by_key
                .keys()
                .find(|k| k.contains(&nv_key) || nv_key.contains(k.as_str()))
                .cloned()
        };

        if let Some(k) = matched_key {
            if let Some(existing) = by_key.get_mut(&k) {
                existing.vendor = "NVIDIA".to_string();
                existing.kind = GpuKind::Discrete;
                if nv.usage_percent.is_some() {
                    existing.usage_percent = nv.usage_percent;
                }
                if nv.vram_total_bytes.is_some() {
                    existing.vram_total_bytes = nv.vram_total_bytes;
                }
                if nv.vram_used_bytes.is_some() {
                    existing.vram_used_bytes = nv.vram_used_bytes;
                }
                if nv.temperature_celsius.is_some() {
                    existing.temperature_celsius = nv.temperature_celsius;
                }
                if nv.driver_version.is_some() {
                    existing.driver_version = nv.driver_version;
                }
            }
        } else {
            by_key.insert(nv_key, nv);
        }
    }

    summarize_gpu_topology(by_key.into_values().collect())
}

pub fn parse_macos_displays_gpu(raw: &str) -> Vec<GpuTelemetryEntry> {
    let mut entries = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_vendor: Option<String> = None;
    let mut current_cores: Option<u32> = None;
    let mut current_vram: Option<u64> = None;

    let flush = |entries: &mut Vec<GpuTelemetryEntry>,
                 name: &mut Option<String>,
                 vendor: &mut Option<String>,
                 cores: &mut Option<u32>,
                 vram: &mut Option<u64>| {
        if let Some(n) = name.take() {
            let v = infer_gpu_vendor(&n, vendor.as_deref());
            let k = classify_gpu_kind(&n, &v, *vram);
            entries.push(GpuTelemetryEntry {
                name: n,
                vendor: v,
                kind: k,
                usage_percent: None,
                vram_total_bytes: if k == GpuKind::Unified { None } else { *vram },
                vram_used_bytes: None,
                temperature_celsius: None,
                core_count: *cores,
                driver_version: None,
            });
        }
        *vendor = None;
        *cores = None;
        *vram = None;
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        let Some((key, val)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "Chipset Model" => {
                flush(
                    &mut entries,
                    &mut current_name,
                    &mut current_vendor,
                    &mut current_cores,
                    &mut current_vram,
                );
                if !val.is_empty() {
                    current_name = Some(val.to_string());
                }
            }
            "Vendor" => {
                if !val.is_empty() {
                    current_vendor = Some(val.to_string());
                }
            }
            "Total Number of Cores" => {
                current_cores = val.parse::<u32>().ok();
            }
            "VRAM (Total)" | "VRAM (Dynamic, Max)" => {
                let parts: Vec<&str> = val.split_whitespace().collect();
                if parts.len() >= 2 {
                    if let Ok(num) = parts[0].parse::<f64>() {
                        let mult = match parts[1].to_ascii_uppercase().as_str() {
                            "GB" => 1024.0 * 1024.0 * 1024.0,
                            "MB" => 1024.0 * 1024.0,
                            _ => 1.0,
                        };
                        current_vram = Some((num * mult).round() as u64);
                    }
                }
            }
            _ => {}
        }
    }
    flush(
        &mut entries,
        &mut current_name,
        &mut current_vendor,
        &mut current_cores,
        &mut current_vram,
    );
    entries
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn cached_macos_gpus() -> (String, Vec<GpuTelemetryEntry>, Option<GpuTelemetryEntry>) {
    static MACOS_GPU_CACHE: OnceLock<(String, Vec<GpuTelemetryEntry>, Option<GpuTelemetryEntry>)> =
        OnceLock::new();
    MACOS_GPU_CACHE
        .get_or_init(|| {
            let parsed = run_stdout(
                "system_profiler",
                &["SPDisplaysDataType", "-detailLevel", "mini"],
            )
            .map(|out| parse_macos_displays_gpu(&out))
            .unwrap_or_default();
            summarize_gpu_topology(parsed)
        })
        .clone()
}

#[cfg(target_os = "windows")]
fn probe_nvidia_smi_windows() -> Vec<GpuTelemetryEntry> {
    use std::os::windows::process::CommandExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    static NVIDIA_SMI_MISSING: AtomicBool = AtomicBool::new(false);
    if NVIDIA_SMI_MISSING.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let out = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,utilization.gpu,memory.total,memory.used,temperature.gpu,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let output = match out {
        Ok(o) => o,
        Err(err) => {
            if err.kind() == std::io::ErrorKind::NotFound {
                NVIDIA_SMI_MISSING.store(true, Ordering::Relaxed);
            }
            return Vec::new();
        }
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_nvidia_smi_csv(&text)
}

#[cfg(target_os = "windows")]
fn probe_windows_non_nvidia_gpu_usage() -> Option<u8> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    static CACHE: OnceLock<Mutex<(Option<Instant>, Option<u8>)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new((None, None)));
    if let Ok(guard) = cache.lock() {
        if let Some(last) = guard.0 {
            if last.elapsed() < std::time::Duration::from_secs(15) {
                return guard.1;
            }
        }
    }
    const PS_GPU_ENGINE: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$engines = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Property Name,UtilizationPercentage |
  Where-Object { $_.Name -like '*engtype_3D*' -or $_.Name -like '*engtype_Compute*' -or $_.Name -like '*engtype_VideoDecode*' }
if (-not $engines) { exit 0 }
$byType = @{}
foreach ($e in $engines) {
  if ($e.Name -match 'engtype_([A-Za-z0-9]+)') {
    $k = $Matches[1]
    $byType[$k] = [double]($byType[$k]) + [double]$e.UtilizationPercentage
  }
}
if ($byType.Count -gt 0) {
  $max = ($byType.Values | Measure-Object -Maximum).Maximum
  [int][math]::Min(100, [math]::Round($max))
}
"#;
    let sampled = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", PS_GPU_ENGINE])
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u8>()
                .ok()
                .map(|v| v.min(100))
        });
    if let Ok(mut guard) = cache.lock() {
        guard.0 = Some(Instant::now());
        guard.1 = sampled;
    }
    sampled
}

#[cfg(target_os = "windows")]
mod win_native {
    use super::{RawWindowsDisk, RawWindowsGpu, RawWindowsProcess, RawWindowsTelemetry};
    use std::sync::OnceLock;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }
    impl FileTime {
        fn to_u64(self) -> u64 {
            ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
        }
    }

    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Default)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[allow(dead_code)]
    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[allow(dead_code)]
    #[repr(C)]
    struct MibIfRow {
        wsz_name: [u16; 256],
        dw_index: u32,
        dw_type: u32,
        dw_mtu: u32,
        dw_speed: u32,
        dw_phys_addr_len: u32,
        b_phys_addr: [u8; 8],
        dw_admin_status: u32,
        dw_oper_status: u32,
        dw_last_change: u32,
        dw_in_octets: u32,
        dw_in_ucast_pkts: u32,
        dw_in_nucast_pkts: u32,
        dw_in_discards: u32,
        dw_in_errors: u32,
        dw_in_unknown_protos: u32,
        dw_out_octets: u32,
        dw_out_ucast_pkts: u32,
        dw_out_nucast_pkts: u32,
        dw_out_discards: u32,
        dw_out_errors: u32,
        dw_out_qlen: u32,
        dw_descr_len: u32,
        b_descr: [u8; 256],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
        fn GetLogicalDriveStringsW(n_buffer_length: u32, lp_buffer: *mut u16) -> u32;
        fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
        fn GetVolumeInformationW(
            lp_root_path_name: *const u16,
            lp_volume_name_buffer: *mut u16,
            n_volume_name_size: u32,
            lp_volume_serial_number: *mut u32,
            lp_maximum_component_length: *mut u32,
            lp_file_system_flags: *mut u32,
            lp_file_system_name_buffer: *mut u16,
            n_file_system_name_size: u32,
        ) -> i32;
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> isize;
        fn GetProcessTimes(
            h_process: isize,
            lp_creation_time: *mut FileTime,
            lp_exit_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
        fn K32GetProcessMemoryInfo(
            process: isize,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            h_key: isize,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut isize,
        ) -> i32;
        fn RegEnumKeyExW(
            h_key: isize,
            dw_index: u32,
            lp_name: *mut u16,
            lpcch_name: *mut u32,
            lp_reserved: *mut u32,
            lp_class: *mut u16,
            lpcch_class: *mut u32,
            lpft_last_write_time: *mut FileTime,
        ) -> i32;
        fn RegQueryValueExW(
            h_key: isize,
            lp_value_name: *const u16,
            lp_reserved: *mut u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;
        fn RegCloseKey(h_key: isize) -> i32;
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetIfTable(p_if_table: *mut u8, pdw_size: *mut u32, b_order: i32) -> u32;
    }

    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    const KEY_READ: u32 = 0x0002_0019;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_BINARY: u32 = 3;
    const REG_DWORD: u32 = 4;
    const REG_QWORD: u32 = 11;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    fn wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn from_wide_null(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len]).trim().to_string()
    }

    fn reg_read_string(h_key: isize, value_name: &str) -> Option<String> {
        let name_w = wide_null(value_name);
        let mut reg_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let status = unsafe {
            RegQueryValueExW(
                h_key,
                name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut reg_type,
                std::ptr::null_mut(),
                &mut byte_len,
            )
        };
        if status != 0 || byte_len < 2 || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) {
            return None;
        }
        let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
        let mut out_len = (buf.len() * 2) as u32;
        let status2 = unsafe {
            RegQueryValueExW(
                h_key,
                name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut reg_type,
                buf.as_mut_ptr().cast::<u8>(),
                &mut out_len,
            )
        };
        if status2 != 0 {
            return None;
        }
        let s = from_wide_null(&buf);
        (!s.is_empty()).then_some(s)
    }

    fn reg_read_vram_bytes(h_key: isize, value_name: &str) -> Option<u64> {
        let name_w = wide_null(value_name);
        let mut reg_type: u32 = 0;
        let mut buf = [0u8; 16];
        let mut byte_len = buf.len() as u32;
        let status = unsafe {
            RegQueryValueExW(
                h_key,
                name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut reg_type,
                buf.as_mut_ptr(),
                &mut byte_len,
            )
        };
        if status != 0 || byte_len == 0 {
            return None;
        }
        let val = match reg_type {
            REG_QWORD if byte_len >= 8 => u64::from_le_bytes(buf[..8].try_into().ok()?),
            REG_DWORD if byte_len >= 4 => u32::from_le_bytes(buf[..4].try_into().ok()?) as u64,
            REG_BINARY if byte_len >= 8 => u64::from_le_bytes(buf[..8].try_into().ok()?),
            REG_BINARY if byte_len >= 4 => u32::from_le_bytes(buf[..4].try_into().ok()?) as u64,
            _ => return None,
        };
        (val > 0).then_some(val)
    }

    fn read_static_cpu_name() -> Option<String> {
        let subkey = wide_null(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
        let mut h_key: isize = 0;
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut h_key) }
            != 0
        {
            return None;
        }
        let name = reg_read_string(h_key, "ProcessorNameString");
        unsafe { RegCloseKey(h_key) };
        name
    }

    fn read_static_registry_gpus() -> Vec<RawWindowsGpu> {
        let base =
            wide_null(r"SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}");
        let mut h_class: isize = 0;
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, base.as_ptr(), 0, KEY_READ, &mut h_class) }
            != 0
        {
            return Vec::new();
        }
        let mut gpus = Vec::new();
        let mut idx: u32 = 0;
        loop {
            let mut name_buf = [0u16; 64];
            let mut name_len = name_buf.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    h_class,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if status != 0 {
                break;
            }
            idx += 1;
            let sub_name = from_wide_null(&name_buf[..name_len as usize]);
            if !sub_name.starts_with('0') {
                continue;
            }
            let sub_w = wide_null(&sub_name);
            let mut h_sub: isize = 0;
            if unsafe { RegOpenKeyExW(h_class, sub_w.as_ptr(), 0, KEY_READ, &mut h_sub) } != 0 {
                continue;
            }
            if let Some(desc) = reg_read_string(h_sub, "DriverDesc") {
                let vram_bytes = reg_read_vram_bytes(h_sub, "HardwareInformation.qwMemorySize")
                    .or_else(|| reg_read_vram_bytes(h_sub, "HardwareInformation.MemorySize"));
                let vendor = reg_read_string(h_sub, "ProviderName");
                let driver_version = reg_read_string(h_sub, "DriverVersion");
                gpus.push(RawWindowsGpu {
                    name: desc,
                    vendor,
                    vram_bytes,
                    adapter_ram_bytes: None,
                    driver_version,
                });
            }
            unsafe { RegCloseKey(h_sub) };
        }
        unsafe { RegCloseKey(h_class) };
        gpus
    }

    fn cached_static_hardware() -> &'static (Option<String>, Vec<RawWindowsGpu>) {
        static HW: OnceLock<(Option<String>, Vec<RawWindowsGpu>)> = OnceLock::new();
        HW.get_or_init(|| (read_static_cpu_name(), read_static_registry_gpus()))
    }

    pub fn enumerate_process_names() -> Option<Vec<String>> {
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE || snap == 0 {
            return None;
        }
        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0u16; 260],
        };
        let mut names = Vec::with_capacity(256);
        if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
            loop {
                let exe = from_wide_null(&entry.sz_exe_file);
                if !exe.is_empty() {
                    names.push(exe);
                }
                if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                    break;
                }
            }
        }
        unsafe { CloseHandle(snap) };
        Some(names)
    }

    fn read_top_processes() -> Vec<RawWindowsProcess> {
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE || snap == 0 {
            return Vec::new();
        }
        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0u16; 260],
        };
        let mut procs = Vec::with_capacity(256);
        if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
            loop {
                let pid = entry.th32_process_id;
                if pid > 4 {
                    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
                    if h != 0 {
                        let mut pmc = ProcessMemoryCounters {
                            cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                            ..Default::default()
                        };
                        let mem_ok = unsafe { K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) } != 0;
                        let mut creation = FileTime::default();
                        let mut exit = FileTime::default();
                        let mut kernel = FileTime::default();
                        let mut user = FileTime::default();
                        let cpu_ms = if unsafe {
                            GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user)
                        } != 0
                        {
                            Some((kernel.to_u64().saturating_add(user.to_u64())) as f64 / 10_000.0)
                        } else {
                            None
                        };
                        unsafe { CloseHandle(h) };
                        if mem_ok {
                            let memory_mb = (pmc.working_set_size as u64 / (1024 * 1024)) as u32;
                            if memory_mb > 0 {
                                let raw_name = from_wide_null(&entry.sz_exe_file);
                                let display = raw_name
                                    .strip_suffix(".exe")
                                    .or_else(|| raw_name.strip_suffix(".EXE"))
                                    .unwrap_or(&raw_name)
                                    .to_string();
                                if !display.is_empty() {
                                    procs.push(RawWindowsProcess {
                                        pid: Some(pid),
                                        name: display,
                                        cpu_percent: 0.0,
                                        cpu_ms,
                                        memory_mb,
                                    });
                                }
                            }
                        }
                    }
                }
                if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                    break;
                }
            }
        }
        unsafe { CloseHandle(snap) };
        procs.sort_by_key(|a| std::cmp::Reverse(a.memory_mb));
        procs.truncate(8);
        procs
    }

    fn read_disks(system_drive: &str) -> Vec<RawWindowsDisk> {
        let mut buf = vec![0u16; 512];
        let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
        if len == 0 {
            return Vec::new();
        }
        let slice = &buf[..len.min(buf.len())];
        let mut disks = Vec::new();
        for part in slice.split(|&c| c == 0) {
            if part.is_empty() {
                continue;
            }
            let mut root_w = part.to_vec();
            root_w.push(0);
            let drive_type = unsafe { GetDriveTypeW(root_w.as_ptr()) };
            // 2 = DRIVE_REMOVABLE, 3 = DRIVE_FIXED
            if drive_type != 2 && drive_type != 3 {
                continue;
            }
            let mut free_avail: u64 = 0;
            let mut total: u64 = 0;
            let mut total_free: u64 = 0;
            let ok = unsafe {
                GetDiskFreeSpaceExW(
                    root_w.as_ptr(),
                    &mut free_avail,
                    &mut total,
                    &mut total_free,
                )
            };
            if ok == 0 || total == 0 {
                continue;
            }
            let mut label_buf = [0u16; 128];
            let label = if unsafe {
                GetVolumeInformationW(
                    root_w.as_ptr(),
                    label_buf.as_mut_ptr(),
                    label_buf.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            } != 0
            {
                let lbl = from_wide_null(&label_buf);
                (!lbl.is_empty()).then_some(lbl)
            } else {
                None
            };
            let mount = String::from_utf16_lossy(part)
                .trim_end_matches('\\')
                .to_string();
            let is_system = mount.eq_ignore_ascii_case(system_drive);
            disks.push(RawWindowsDisk {
                mount,
                label,
                total_bytes: total,
                free_bytes: free_avail,
                is_system,
                removable: drive_type == 2,
            });
        }
        disks
    }

    fn read_network_bytes() -> Option<(u64, u64)> {
        let mut size: u32 = 0;
        let _ = unsafe { GetIfTable(std::ptr::null_mut(), &mut size, 0) };
        if size < 4 {
            return None;
        }
        let mut words = vec![0u32; (size as usize).div_ceil(4) + 16];
        let mut actual_size = (words.len() * 4) as u32;
        let rc = unsafe { GetIfTable(words.as_mut_ptr().cast::<u8>(), &mut actual_size, 0) };
        if rc != 0 {
            return None;
        }
        let num_entries = words[0] as usize;
        let row_size = std::mem::size_of::<MibIfRow>();
        let raw_bytes =
            unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), words.len() * 4) };
        let mut rx: u64 = 0;
        let mut tx: u64 = 0;
        for idx in 0..num_entries {
            let offset = 4 + idx * row_size;
            if offset + row_size > raw_bytes.len() {
                break;
            }
            let row = unsafe {
                std::ptr::read_unaligned(raw_bytes.as_ptr().add(offset).cast::<MibIfRow>())
            };
            // Skip loopback (24) & tunnel (131), require connected/operational (>= 4)
            if row.dw_type == 24 || row.dw_type == 131 || row.dw_oper_status < 4 {
                continue;
            }
            rx = rx.saturating_add(row.dw_in_octets as u64);
            tx = tx.saturating_add(row.dw_out_octets as u64);
        }
        Some((rx, tx))
    }

    #[cfg(test)]
    pub fn assert_abi_sizes() {
        assert_eq!(std::mem::size_of::<MemoryStatusEx>(), 64);
        assert_eq!(std::mem::size_of::<SystemPowerStatus>(), 12);
        assert_eq!(std::mem::size_of::<MibIfRow>(), 860);
    }

    pub fn collect_raw_telemetry() -> RawWindowsTelemetry {
        let (cpu_name, gpus) = cached_static_hardware();
        let system_drive = std::env::var("SystemDrive")
            .ok()
            .map(|s| s.trim().trim_end_matches('\\').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "C:".to_string());

        let mut mem = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            ..Default::default()
        };
        let (mem_total_kb, mem_free_kb, swap_total_mb, swap_used_mb) =
            if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
                let phys_total = mem.ull_total_phys;
                let phys_avail = mem.ull_avail_phys;
                let phys_used = phys_total.saturating_sub(phys_avail);
                let pf_total = mem.ull_total_page_file.saturating_sub(phys_total);
                let commit_used = mem
                    .ull_total_page_file
                    .saturating_sub(mem.ull_avail_page_file);
                let pf_used = commit_used.saturating_sub(phys_used).min(pf_total);
                (
                    Some(phys_total / 1024),
                    Some(phys_avail / 1024),
                    Some(pf_total / (1024 * 1024)),
                    Some(pf_used / (1024 * 1024)),
                )
            } else {
                (None, None, None, None)
            };

        let mut power = SystemPowerStatus::default();
        let (battery_percent, battery_status) = if unsafe { GetSystemPowerStatus(&mut power) } != 0
        {
            let no_battery = (power.battery_flag & 128) != 0;
            if no_battery {
                (None, None)
            } else {
                let pct = (power.battery_life_percent <= 100).then_some(power.battery_life_percent);
                let status = match power.ac_line_status {
                    1 => Some(2u16),
                    0 => Some(1u16),
                    _ => None,
                };
                (pct, status)
            }
        } else {
            (None, None)
        };

        let disks = read_disks(&system_drive);
        let primary_disk = disks.iter().find(|d| d.is_system).or_else(|| disks.first());
        let (net_rx_bytes, net_tx_bytes) = match read_network_bytes() {
            Some((rx, tx)) => (Some(rx), Some(tx)),
            None => (None, None),
        };
        let top_processes = read_top_processes();

        RawWindowsTelemetry {
            cpu_name: cpu_name.clone(),
            cpu_percent: None,
            mem_total_kb,
            mem_free_kb,
            swap_total_mb,
            swap_used_mb,
            disk_mount: primary_disk.map(|d| d.mount.clone()).or(Some(system_drive)),
            disk_total_bytes: primary_disk.map(|d| d.total_bytes),
            disk_free_bytes: primary_disk.map(|d| d.free_bytes),
            disks,
            battery_percent,
            battery_status,
            net_rx_bytes,
            net_tx_bytes,
            gpus: gpus.clone(),
            top_processes,
        }
    }
}

#[cfg(target_os = "windows")]
fn read_windows_system_times() -> Option<(u64, u64, u64)> {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }
    impl FileTime {
        fn to_u64(self) -> u64 {
            ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
        }
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(
            lp_idle_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
    }
    let mut idle = FileTime::default();
    let mut kernel = FileTime::default();
    let mut user = FileTime::default();
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    Some((idle.to_u64(), kernel.to_u64(), user.to_u64()))
}

#[cfg(target_os = "windows")]
fn windows_delta_tracker() -> &'static Mutex<WindowsTelemetryDeltaTracker> {
    static TRACKER: OnceLock<Mutex<WindowsTelemetryDeltaTracker>> = OnceLock::new();
    TRACKER.get_or_init(|| Mutex::new(WindowsTelemetryDeltaTracker::default()))
}

#[cfg(target_os = "windows")]
fn windows_monotonic_secs() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

#[cfg(test)]
pub(crate) fn parse_windows_telemetry_json(
    raw_json: &str,
    collected_at: String,
    cpu_cores: u32,
    running_creative_apps: Vec<DetectedCreativeApp>,
    process_probe_limited: bool,
) -> Option<SystemHealthSnapshot> {
    parse_windows_telemetry_json_with_gpu_probes(
        raw_json,
        Vec::new(),
        None,
        None,
        0.0,
        collected_at,
        cpu_cores,
        running_creative_apps,
        process_probe_limited,
    )
}

#[cfg(test)]
pub(crate) fn parse_windows_telemetry_json_with_nvidia(
    raw_json: &str,
    nvidia_gpus: Vec<GpuTelemetryEntry>,
    collected_at: String,
    cpu_cores: u32,
    running_creative_apps: Vec<DetectedCreativeApp>,
    process_probe_limited: bool,
) -> Option<SystemHealthSnapshot> {
    parse_windows_telemetry_json_with_gpu_probes(
        raw_json,
        nvidia_gpus,
        None,
        None,
        0.0,
        collected_at,
        cpu_cores,
        running_creative_apps,
        process_probe_limited,
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_windows_telemetry_json_with_gpu_probes(
    raw_json: &str,
    nvidia_gpus: Vec<GpuTelemetryEntry>,
    fallback_gpu_usage_percent: Option<u8>,
    tracker: Option<&mut WindowsTelemetryDeltaTracker>,
    now_secs: f64,
    collected_at: String,
    cpu_cores: u32,
    running_creative_apps: Vec<DetectedCreativeApp>,
    process_probe_limited: bool,
) -> Option<SystemHealthSnapshot> {
    let parsed: RawWindowsTelemetry = serde_json::from_str(raw_json.trim()).ok()?;
    Some(build_windows_snapshot_from_raw(
        parsed,
        nvidia_gpus,
        fallback_gpu_usage_percent,
        tracker,
        now_secs,
        collected_at,
        cpu_cores,
        running_creative_apps,
        process_probe_limited,
    ))
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_windows_snapshot_from_raw(
    parsed: RawWindowsTelemetry,
    nvidia_gpus: Vec<GpuTelemetryEntry>,
    fallback_gpu_usage_percent: Option<u8>,
    tracker: Option<&mut WindowsTelemetryDeltaTracker>,
    now_secs: f64,
    collected_at: String,
    cpu_cores: u32,
    running_creative_apps: Vec<DetectedCreativeApp>,
    process_probe_limited: bool,
) -> SystemHealthSnapshot {
    let (gpu_architecture, mut gpus, mut primary_gpu) =
        merge_windows_gpus(parsed.gpus, nvidia_gpus);
    if let Some(usage) = fallback_gpu_usage_percent {
        if let Some(primary) = primary_gpu.as_mut() {
            if primary.usage_percent.is_none() {
                primary.usage_percent = Some(usage.min(100));
                if let Some(entry) = gpus.iter_mut().find(|g| g.name == primary.name) {
                    entry.usage_percent = Some(usage.min(100));
                }
            }
        }
    }
    let memory_total_bytes = parsed.mem_total_kb.map(|kb| kb.saturating_mul(1024));
    let memory_available_bytes = parsed.mem_free_kb.map(|kb| kb.saturating_mul(1024));
    let memory_used_bytes = match (memory_total_bytes, memory_available_bytes) {
        (Some(t), Some(a)) => Some(t.saturating_sub(a)),
        _ => None,
    };
    let memory_used_percent = match (memory_total_bytes, memory_used_bytes) {
        (Some(total), Some(used)) if total > 0 => Some(
            ((used as f64 / total as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8,
        ),
        _ => None,
    };
    let swap_total_bytes = parsed
        .swap_total_mb
        .map(|mb| mb.saturating_mul(1024 * 1024));
    let swap_used_bytes = parsed.swap_used_mb.map(|mb| mb.saturating_mul(1024 * 1024));
    let memory_pressure = compute_memory_pressure(memory_used_percent, swap_used_bytes);

    let mut disks: Vec<DiskVolumeEntry> = parsed
        .disks
        .into_iter()
        .filter(|d| !d.mount.trim().is_empty() && d.total_bytes > 0)
        .map(|d| {
            let mount = d.mount.trim().trim_end_matches('\\').to_string();
            let used_bytes = d.total_bytes.saturating_sub(d.free_bytes);
            let used_percent = ((used_bytes as f64 / d.total_bytes as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            let label = d
                .label
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            DiskVolumeEntry {
                mount,
                label,
                total_bytes: d.total_bytes,
                used_bytes,
                available_bytes: d.free_bytes,
                used_percent,
                is_system: d.is_system,
                removable: d.removable,
            }
        })
        .collect();
    disks.sort_by(|a, b| {
        b.is_system
            .cmp(&a.is_system)
            .then_with(|| a.mount.cmp(&b.mount))
    });

    let primary_disk = disks.first().cloned();
    let disk_mount = primary_disk
        .as_ref()
        .map(|d| d.mount.clone())
        .or(parsed.disk_mount)
        .unwrap_or_else(|| "C:".to_string());
    let disk_total_bytes = primary_disk
        .as_ref()
        .map(|d| d.total_bytes)
        .or(parsed.disk_total_bytes);
    let disk_available_bytes = primary_disk
        .as_ref()
        .map(|d| d.available_bytes)
        .or(parsed.disk_free_bytes);
    let disk_used_bytes = primary_disk.as_ref().map(|d| d.used_bytes).or_else(|| {
        match (disk_total_bytes, disk_available_bytes) {
            (Some(t), Some(a)) => Some(t.saturating_sub(a)),
            _ => None,
        }
    });
    let disk_used_percent = primary_disk.as_ref().map(|d| d.used_percent).or_else(|| {
        match (disk_total_bytes, disk_used_bytes) {
            (Some(t), Some(u)) if t > 0 => {
                Some(((u as f64 / t as f64) * 100.0).round().clamp(0.0, 100.0) as u8)
            }
            _ => None,
        }
    });
    if disks.is_empty() {
        if let (Some(total), Some(used), Some(avail), Some(pct)) = (
            disk_total_bytes,
            disk_used_bytes,
            disk_available_bytes,
            disk_used_percent,
        ) {
            disks.push(DiskVolumeEntry {
                mount: disk_mount.clone(),
                label: Some("系统盘".to_string()),
                total_bytes: total,
                used_bytes: used,
                available_bytes: avail,
                used_percent: pct,
                is_system: true,
                removable: false,
            });
        }
    }

    let (power_source, charging_state) = match (parsed.battery_percent, parsed.battery_status) {
        (None, _) => (PowerSource::Ac, ChargingState::Desktop),
        (Some(pct), Some(2 | 6 | 7 | 8 | 9)) => (
            PowerSource::Ac,
            if pct >= 99 {
                ChargingState::Charged
            } else {
                ChargingState::Charging
            },
        ),
        (Some(_), Some(1)) => (PowerSource::Battery, ChargingState::Discharging),
        (Some(_), _) => (PowerSource::Unknown, ChargingState::Unknown),
    };

    let ((net_rx_bytes_per_sec, net_tx_bytes_per_sec), proc_cpu_map) = match tracker {
        Some(delta) => (
            delta.sample_network_rates(now_secs, parsed.net_rx_bytes, parsed.net_tx_bytes),
            delta.sample_process_cpu_percents(now_secs, cpu_cores, &parsed.top_processes),
        ),
        None => ((None, None), HashMap::new()),
    };

    let mut top_processes: Vec<ProcessUsageEntry> = parsed
        .top_processes
        .into_iter()
        .map(|p| {
            let lower = p.name.to_ascii_lowercase();
            let is_creative = CREATIVE_SIGNATURES
                .iter()
                .any(|sig| sig.patterns.iter().any(|pat| lower.contains(pat)));
            let computed_cpu = p
                .pid
                .and_then(|pid| proc_cpu_map.get(&pid).copied())
                .unwrap_or(p.cpu_percent);
            ProcessUsageEntry {
                name: p.name,
                cpu_percent: computed_cpu,
                memory_mb: p.memory_mb,
                is_creative,
            }
        })
        .collect();
    top_processes.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.memory_mb.cmp(&a.memory_mb))
    });
    top_processes.truncate(5);

    SystemHealthSnapshot {
        platform: "windows".to_string(),
        collected_at,
        chip_name: parsed
            .cpu_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        machine_model: None,
        cpu_cores,
        perf_cores: None,
        eff_cores: None,
        load_avg_1m: None,
        load_avg_5m: None,
        cpu_usage_percent: parsed
            .cpu_percent
            .map(|v| v.round().clamp(0.0, 100.0) as u8),
        gpu_architecture,
        gpus,
        primary_gpu,
        memory_total_bytes,
        memory_used_bytes,
        memory_available_bytes,
        memory_used_percent,
        memory_active_bytes: None,
        memory_wired_bytes: None,
        memory_compressed_bytes: None,
        swap_total_bytes,
        swap_used_bytes,
        memory_pressure,
        disk_mount,
        disk_total_bytes,
        disk_used_bytes,
        disk_available_bytes,
        disk_used_percent,
        disks,
        battery_percent: parsed.battery_percent,
        power_source,
        charging_state,
        battery_remaining_text: None,
        battery_cycle_count: None,
        battery_health_percent: None,
        battery_temp_celsius: None,
        adapter_watts: None,
        thermal_state: "normal".to_string(),
        net_rx_bytes_per_sec,
        net_tx_bytes_per_sec,
        top_processes,
        running_creative_apps,
        process_probe_limited,
    }
}

#[cfg(target_os = "windows")]
fn collect_windows_system_health(
    collected_at: String,
    cpu_cores: u32,
    running_creative_apps: Vec<DetectedCreativeApp>,
    process_probe_limited: bool,
) -> Option<SystemHealthSnapshot> {
    // Seed initial GetSystemTimes baseline before the parallel GPU probe so even
    // the very first cold telemetry call produces an immediate, real CPU reading.
    let needs_seed = windows_delta_tracker()
        .lock()
        .ok()
        .map(|g| g.prev_cpu_times.is_none())
        .unwrap_or(false);
    if needs_seed {
        if let Some((idle, kernel, user)) = read_windows_system_times() {
            if let Ok(mut g) = windows_delta_tracker().lock() {
                let _ = g.sample_cpu_percent(idle, kernel, user);
            }
        }
    }

    // Collect all OS metrics via pure Win32 FFI (<10 ms, zero PowerShell/WMI)
    // in parallel with discrete GPU probing (nvidia-smi ~50-90 ms).
    let (raw, (nvidia_gpus, fallback_gpu_usage)) = std::thread::scope(|s| {
        let gpu_handle = s.spawn(|| {
            let nv = probe_nvidia_smi_windows();
            if !nv.is_empty() {
                (nv, None)
            } else {
                (Vec::new(), probe_windows_non_nvidia_gpu_usage())
            }
        });
        let raw = win_native::collect_raw_telemetry();
        let gpu = gpu_handle.join().unwrap_or((Vec::new(), None));
        (raw, gpu)
    });

    let now_secs = windows_monotonic_secs();
    let mut guard = windows_delta_tracker().lock().ok();
    let win32_cpu_pct = read_windows_system_times().and_then(|(idle, kernel, user)| {
        guard
            .as_deref_mut()
            .and_then(|t| t.sample_cpu_percent(idle, kernel, user))
    });
    let mut snap = build_windows_snapshot_from_raw(
        raw,
        nvidia_gpus,
        fallback_gpu_usage,
        guard.as_deref_mut(),
        now_secs,
        collected_at,
        cpu_cores,
        running_creative_apps,
        process_probe_limited,
    );
    if let Some(pct) = win32_cpu_pct {
        snap.cpu_usage_percent = Some(pct);
    }
    Some(snap)
}

pub fn collect_system_health() -> SystemHealthSnapshot {
    let collected_at = chrono::Utc::now().to_rfc3339();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);

    let (running_creative_apps, process_probe_limited) = probe_running_creative_apps();

    #[cfg(target_os = "macos")]
    {
        let chip_name = run_stdout("sysctl", &["-n", "machdep.cpu.brand_string"])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let machine_model = run_stdout("sysctl", &["-n", "hw.model"])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let perf_cores = run_stdout("sysctl", &["-n", "hw.perflevel0.physicalcpu"])
            .and_then(|s| s.trim().parse::<u32>().ok());
        let eff_cores = run_stdout("sysctl", &["-n", "hw.perflevel1.physicalcpu"])
            .and_then(|s| s.trim().parse::<u32>().ok());

        let (load_avg_1m, load_avg_5m) = run_stdout("sysctl", &["-n", "vm.loadavg"])
            .map(|s| parse_loadavg_output(&s))
            .unwrap_or((None, None));

        let cpu_usage_percent = load_avg_1m.map(|l1| {
            let ratio = l1 / (cpu_cores.max(1) as f64);
            (ratio * 100.0).round().clamp(0.0, 100.0) as u8
        });

        let memory_total_bytes =
            run_stdout("sysctl", &["-n", "hw.memsize"]).and_then(|s| s.trim().parse::<u64>().ok());

        let vm_stat_raw = run_stdout("vm_stat", &[]);
        let (memory_used_bytes, memory_available_bytes) = vm_stat_raw
            .as_deref()
            .map(|s| parse_vm_stat_output(s, memory_total_bytes))
            .unwrap_or((None, None));
        let mem_breakdown = vm_stat_raw
            .as_deref()
            .map(parse_vm_stat_breakdown)
            .unwrap_or_default();
        let (swap_total_bytes, swap_used_bytes) = run_stdout("sysctl", &["-n", "vm.swapusage"])
            .map(|s| parse_swapusage_output(&s))
            .unwrap_or((None, None));

        let memory_used_percent = match (memory_total_bytes, memory_used_bytes) {
            (Some(total), Some(used)) if total > 0 => Some(
                ((used as f64 / total as f64) * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u8,
            ),
            _ => None,
        };
        let memory_pressure = compute_memory_pressure(memory_used_percent, swap_used_bytes);

        let macos_disks = run_stdout("df", &["-Pk"])
            .map(|s| parse_macos_df_volumes(&s))
            .unwrap_or_default();
        let (disk_mount, disk_parsed) = if let Some(sys) = macos_disks.first() {
            (
                sys.mount.clone(),
                Some(ParsedDiskUsage {
                    total_bytes: sys.total_bytes,
                    used_bytes: sys.used_bytes,
                    available_bytes: sys.available_bytes,
                    used_percent: sys.used_percent,
                }),
            )
        } else if let Some(parsed) =
            run_stdout("df", &["-Pk", "/System/Volumes/Data"]).and_then(|s| parse_df_pk_output(&s))
        {
            ("/System/Volumes/Data".to_string(), Some(parsed))
        } else {
            (
                "/".to_string(),
                run_stdout("df", &["-Pk", "/"]).and_then(|s| parse_df_pk_output(&s)),
            )
        };

        let battery = run_stdout("pmset", &["-g", "batt"])
            .map(|s| parse_pmset_output(&s))
            .unwrap_or(ParsedBatteryInfo {
                battery_percent: None,
                power_source: PowerSource::Unknown,
                charging_state: ChargingState::Unknown,
                remaining_text: None,
            });
        let batt_details = run_stdout("ioreg", &["-rn", "AppleSmartBattery"])
            .map(|s| parse_ioreg_battery_output(&s))
            .unwrap_or_default();
        let thermal_state = run_stdout("pmset", &["-g", "therm"])
            .map(|s| parse_thermal_state(&s))
            .unwrap_or_else(|| "normal".to_string());
        let (net_rx_bytes_per_sec, net_tx_bytes_per_sec) = sample_network_rates_macos();
        let top_processes = probe_top_processes_macos();
        let (gpu_architecture, gpus, primary_gpu) = cached_macos_gpus();

        SystemHealthSnapshot {
            platform: "macos".to_string(),
            collected_at,
            chip_name,
            machine_model,
            cpu_cores,
            perf_cores,
            eff_cores,
            load_avg_1m,
            load_avg_5m,
            cpu_usage_percent,
            gpu_architecture,
            gpus,
            primary_gpu,
            memory_total_bytes,
            memory_used_bytes,
            memory_available_bytes,
            memory_used_percent,
            memory_active_bytes: mem_breakdown.active_bytes,
            memory_wired_bytes: mem_breakdown.wired_bytes,
            memory_compressed_bytes: mem_breakdown.compressed_bytes,
            swap_total_bytes,
            swap_used_bytes,
            memory_pressure,
            disk_mount,
            disk_total_bytes: disk_parsed.as_ref().map(|d| d.total_bytes),
            disk_used_bytes: disk_parsed.as_ref().map(|d| d.used_bytes),
            disk_available_bytes: disk_parsed.as_ref().map(|d| d.available_bytes),
            disk_used_percent: disk_parsed.as_ref().map(|d| d.used_percent),
            disks: macos_disks,
            battery_percent: battery.battery_percent,
            power_source: battery.power_source,
            charging_state: battery.charging_state,
            battery_remaining_text: battery.remaining_text,
            battery_cycle_count: batt_details.cycle_count,
            battery_health_percent: batt_details.health_percent,
            battery_temp_celsius: batt_details.temp_celsius,
            adapter_watts: batt_details.adapter_watts,
            thermal_state,
            net_rx_bytes_per_sec,
            net_tx_bytes_per_sec,
            top_processes,
            running_creative_apps,
            process_probe_limited,
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(snap) = collect_windows_system_health(
            collected_at.clone(),
            cpu_cores,
            running_creative_apps.clone(),
            process_probe_limited,
        ) {
            return snap;
        }
        SystemHealthSnapshot {
            platform: "windows".to_string(),
            collected_at,
            chip_name: None,
            machine_model: None,
            cpu_cores,
            perf_cores: None,
            eff_cores: None,
            load_avg_1m: None,
            load_avg_5m: None,
            cpu_usage_percent: None,
            gpu_architecture: "unknown".to_string(),
            gpus: Vec::new(),
            primary_gpu: None,
            memory_total_bytes: None,
            memory_used_bytes: None,
            memory_available_bytes: None,
            memory_used_percent: None,
            memory_active_bytes: None,
            memory_wired_bytes: None,
            memory_compressed_bytes: None,
            swap_total_bytes: None,
            swap_used_bytes: None,
            memory_pressure: "normal".to_string(),
            disk_mount: "C:".to_string(),
            disk_total_bytes: None,
            disk_used_bytes: None,
            disk_available_bytes: None,
            disk_used_percent: None,
            disks: Vec::new(),
            battery_percent: None,
            power_source: PowerSource::Unknown,
            charging_state: ChargingState::Unknown,
            battery_remaining_text: None,
            battery_cycle_count: None,
            battery_health_percent: None,
            battery_temp_celsius: None,
            adapter_watts: None,
            thermal_state: "normal".to_string(),
            net_rx_bytes_per_sec: None,
            net_tx_bytes_per_sec: None,
            top_processes: Vec::new(),
            running_creative_apps,
            process_probe_limited,
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let (disk_mount, disk_parsed) = (
            "/".to_string(),
            run_stdout("df", &["-Pk", "/"]).and_then(|s| parse_df_pk_output(&s)),
        );
        SystemHealthSnapshot {
            platform: std::env::consts::OS.to_string(),
            collected_at,
            chip_name: None,
            machine_model: None,
            cpu_cores,
            perf_cores: None,
            eff_cores: None,
            load_avg_1m: None,
            load_avg_5m: None,
            cpu_usage_percent: None,
            gpu_architecture: "unknown".to_string(),
            gpus: Vec::new(),
            primary_gpu: None,
            memory_total_bytes: None,
            memory_used_bytes: None,
            memory_available_bytes: None,
            memory_used_percent: None,
            memory_active_bytes: None,
            memory_wired_bytes: None,
            memory_compressed_bytes: None,
            swap_total_bytes: None,
            swap_used_bytes: None,
            memory_pressure: "normal".to_string(),
            disk_mount,
            disk_total_bytes: disk_parsed.as_ref().map(|d| d.total_bytes),
            disk_used_bytes: disk_parsed.as_ref().map(|d| d.used_bytes),
            disk_available_bytes: disk_parsed.as_ref().map(|d| d.available_bytes),
            disk_used_percent: disk_parsed.as_ref().map(|d| d.used_percent),
            disks: Vec::new(),
            battery_percent: None,
            power_source: PowerSource::Unknown,
            charging_state: ChargingState::Unknown,
            battery_remaining_text: None,
            battery_cycle_count: None,
            battery_health_percent: None,
            battery_temp_celsius: None,
            adapter_watts: None,
            thermal_state: "normal".to_string(),
            net_rx_bytes_per_sec: None,
            net_tx_bytes_per_sec: None,
            top_processes: Vec::new(),
            running_creative_apps,
            process_probe_limited,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pmset_full_and_sandboxed_outputs() {
        let full = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=123)\t82%; discharging; 4:15 remaining present: true\n";
        let p = parse_pmset_output(full);
        assert_eq!(p.power_source, PowerSource::Battery);
        assert_eq!(p.charging_state, ChargingState::Discharging);
        assert_eq!(p.battery_percent, Some(82));
        assert_eq!(p.remaining_text.as_deref(), Some("4:15"));

        let ac_charging = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=123)\t96%; charging; 0:18 remaining present: true\n";
        let p2 = parse_pmset_output(ac_charging);
        assert_eq!(p2.power_source, PowerSource::Ac);
        assert_eq!(p2.charging_state, ChargingState::Charging);
        assert_eq!(p2.battery_percent, Some(96));

        let sandboxed = "Now drawing from 'AC Power'\n";
        let p3 = parse_pmset_output(sandboxed);
        assert_eq!(p3.power_source, PowerSource::Ac);
        assert_eq!(p3.charging_state, ChargingState::Desktop);
        assert_eq!(p3.battery_percent, None);
    }

    #[test]
    fn parses_df_and_vm_stat_and_loadavg() {
        let df_sample = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 971350180 845112000 101238180 90% /System/Volumes/Data\n";
        let disk = parse_df_pk_output(df_sample).unwrap();
        assert_eq!(disk.used_percent, 87);
        assert_eq!(disk.total_bytes, 971_350_180 * 1024);

        let vm_sample = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free: 10000.\nPages active: 200000.\nPages wired down: 100000.\nPages occupied by compressor: 50000.\n";
        let total = 16 * 1024 * 1024 * 1024u64;
        let (used, avail) = parse_vm_stat_output(vm_sample, Some(total));
        assert_eq!(used, Some(350_000 * 16384));
        assert_eq!(avail, Some(total - 350_000 * 16384));

        assert_eq!(
            parse_loadavg_output("{ 2.45 1.98 1.67 }"),
            (Some(2.45), Some(1.98))
        );
    }

    #[test]
    fn matches_creative_apps_and_filters_helpers() {
        let lines = vec![
            "/Applications/Adobe Illustrator 2026/Adobe Illustrator.app/Contents/MacOS/Adobe Illustrator".to_string(),
            "/Applications/Figma.app/Contents/Frameworks/Figma Helper (Renderer).app/Contents/MacOS/Figma Helper".to_string(),
            "/Applications/Figma.app/Contents/MacOS/Figma".to_string(),
            "/Applications/VideoFusion-macOS.app/Contents/MacOS/JianyingPro".to_string(),
            "/Applications/Antigravity.app/Contents/MacOS/Antigravity".to_string(),
        ];
        let matched = match_creative_processes(&lines);
        let ids: Vec<&str> = matched.iter().map(|m| m.app_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["adobe-illustrator", "antigravity", "figma", "jianying"]
        );
    }

    #[test]
    fn parses_swapusage_and_ioreg_battery_details() {
        let (total, used) = parse_swapusage_output(
            "total = 2048.00M  used = 512.00M  free = 1536.00M  (encrypted)",
        );
        assert_eq!(total, Some(2048 * 1024 * 1024));
        assert_eq!(used, Some(512 * 1024 * 1024));

        let ioreg = r#"
          "CycleCount" = 42
          "DesignCapacity" = 6000
          "AppleRawMaxCapacity" = 5760
          "Temperature" = 3045
          "AdapterDetails" = {"Watts"=96,"Name"="96W USB-C Power Adapter"}
        "#;
        let parsed = parse_ioreg_battery_output(ioreg);
        assert_eq!(parsed.cycle_count, Some(42));
        assert_eq!(parsed.health_percent, Some(96));
        assert_eq!(parsed.temp_celsius, Some(30.5));
        assert_eq!(parsed.adapter_watts, Some(96));
    }

    #[test]
    fn parses_windows_cim_telemetry_json() {
        let sample = r#"{
            "cpu_name": "AMD Ryzen 9 7945HX",
            "cpu_percent": 34.2,
            "mem_total_kb": 33554432,
            "mem_free_kb": 16777216,
            "swap_total_mb": 4096,
            "swap_used_mb": 512,
            "disk_mount": "C:",
            "disk_total_bytes": 1000000000000,
            "disk_free_bytes": 250000000000,
            "battery_percent": 84,
            "battery_status": 2,
            "top_processes": [
                {"name": "Illustrator.exe", "cpu_percent": 12.5, "memory_mb": 1480},
                {"name": "Code.exe", "cpu_percent": 4.0, "memory_mb": 620}
            ]
        }"#;
        let snap =
            parse_windows_telemetry_json(sample, "2026-12-07T00:00:00Z".into(), 16, vec![], false)
                .unwrap();
        assert_eq!(snap.platform, "windows");
        assert_eq!(snap.chip_name.as_deref(), Some("AMD Ryzen 9 7945HX"));
        assert_eq!(snap.cpu_usage_percent, Some(34));
        assert_eq!(snap.memory_used_percent, Some(50));
        assert_eq!(snap.disk_used_percent, Some(75));
        assert_eq!(snap.power_source, PowerSource::Ac);
        assert_eq!(snap.charging_state, ChargingState::Charging);
        assert_eq!(snap.top_processes.len(), 2);
        assert!(snap.top_processes[0].is_creative);
    }

    #[test]
    fn parses_nvidia_smi_csv_for_rtx_5090_32gb() {
        let csv = "NVIDIA GeForce RTX 5090, 42, 32607, 11420, 58, 572.83\n";
        let gpus = parse_nvidia_smi_csv(csv);
        assert_eq!(gpus.len(), 1);
        let g = &gpus[0];
        assert_eq!(g.name, "NVIDIA GeForce RTX 5090");
        assert_eq!(g.vendor, "NVIDIA");
        assert_eq!(g.kind, GpuKind::Discrete);
        assert_eq!(g.usage_percent, Some(42));
        assert_eq!(g.vram_total_bytes, Some(32607 * 1024 * 1024));
        assert_eq!(g.vram_used_bytes, Some(11420 * 1024 * 1024));
        assert_eq!(g.temperature_celsius, Some(58.0));
        assert_eq!(g.driver_version.as_deref(), Some("572.83"));
    }

    #[test]
    fn merges_hybrid_ryzen_igpu_and_discrete_rtx_5090_with_virtual_filter() {
        let sample = r#"{
            "cpu_name": "AMD Ryzen 9 9950X3D 16-Core Processor",
            "cpu_percent": 18.4,
            "mem_total_kb": 67108864,
            "mem_free_kb": 40265318,
            "disk_mount": "C:",
            "disk_total_bytes": 2000000000000,
            "disk_free_bytes": 1200000000000,
            "gpus": [
                {
                    "name": "AMD Radeon(TM) Graphics",
                    "vendor": "Advanced Micro Devices, Inc.",
                    "vram_bytes": 536870912,
                    "adapter_ram_bytes": 536870912,
                    "driver_version": "32.0.12011.1036"
                },
                {
                    "name": "NVIDIA GeForce RTX 5090",
                    "vendor": "NVIDIA",
                    "vram_bytes": 34359738368,
                    "adapter_ram_bytes": 4293918720,
                    "driver_version": "32.0.15.7283"
                },
                {
                    "name": "Parsec Virtual Display Adapter",
                    "vendor": "Parsec Cloud, Inc.",
                    "vram_bytes": null,
                    "adapter_ram_bytes": 0,
                    "driver_version": "0.45.0.0"
                }
            ],
            "top_processes": []
        }"#;
        let nv = parse_nvidia_smi_csv("NVIDIA GeForce RTX 5090, 67, 32607, 14336, 61, 572.83\n");
        let snap = parse_windows_telemetry_json_with_nvidia(
            sample,
            nv,
            "2026-12-07T00:00:00Z".into(),
            32,
            vec![],
            false,
        )
        .unwrap();

        assert_eq!(snap.gpu_architecture, "hybrid");
        assert_eq!(snap.gpus.len(), 3);
        let primary = snap.primary_gpu.expect("primary discrete GPU");
        assert_eq!(primary.name, "NVIDIA GeForce RTX 5090");
        assert_eq!(primary.kind, GpuKind::Discrete);
        assert_eq!(primary.usage_percent, Some(67));
        assert_eq!(primary.vram_total_bytes, Some(32607 * 1024 * 1024));
        assert_eq!(primary.vram_used_bytes, Some(14336 * 1024 * 1024));
        assert_eq!(primary.temperature_celsius, Some(61.0));
        assert_eq!(snap.gpus[1].name, "AMD Radeon(TM) Graphics");
        assert_eq!(snap.gpus[1].kind, GpuKind::Integrated);
        assert_eq!(snap.gpus[2].kind, GpuKind::Virtual);
    }

    #[test]
    fn ignores_wmi_4gb_uint32_cap_and_prefers_registry_64bit_vram() {
        let raw = vec![
            RawWindowsGpu {
                name: "AMD Radeon RX 7900 XTX".to_string(),
                vendor: Some("Advanced Micro Devices, Inc.".to_string()),
                vram_bytes: Some(24 * 1024 * 1024 * 1024),
                adapter_ram_bytes: Some(4_293_918_720),
                driver_version: Some("32.0.12033".to_string()),
            },
            RawWindowsGpu {
                name: "NVIDIA GeForce RTX 4080".to_string(),
                vendor: Some("NVIDIA".to_string()),
                vram_bytes: None,
                adapter_ram_bytes: Some(4_293_918_720),
                driver_version: None,
            },
        ];
        let (arch, gpus, primary) = merge_windows_gpus(raw, Vec::new());
        assert_eq!(arch, "discrete");
        assert_eq!(
            primary.unwrap().vram_total_bytes,
            Some(24 * 1024 * 1024 * 1024)
        );
        let rtx = gpus
            .iter()
            .find(|g| g.name == "NVIDIA GeForce RTX 4080")
            .unwrap();
        // 4_293_918_720 is the WMI 32-bit overflow sentinel -> must NOT be reported as 4 GB!
        assert_eq!(rtx.vram_total_bytes, None);
        assert_eq!(rtx.kind, GpuKind::Discrete);
    }

    #[test]
    fn parses_macos_apple_silicon_unified_gpu() {
        let sample = r#"
Graphics/Displays:

    Apple M4 Pro:

      Chipset Model: Apple M4 Pro
      Type: GPU
      Bus: Built-In
      Total Number of Cores: 20
      Vendor: Apple (0x106b)
      Metal Support: Metal 3
"#;
        let gpus = parse_macos_displays_gpu(sample);
        let (arch, list, primary) = summarize_gpu_topology(gpus);
        assert_eq!(arch, "unified");
        assert_eq!(list.len(), 1);
        let p = primary.unwrap();
        assert_eq!(p.name, "Apple M4 Pro");
        assert_eq!(p.kind, GpuKind::Unified);
        assert_eq!(p.core_count, Some(20));
        assert_eq!(p.vram_total_bytes, None);
    }

    #[test]
    fn computes_windows_network_rates_process_cpu_deltas_and_amd_gpu_fallback() {
        let mut tracker = WindowsTelemetryDeltaTracker::default();
        let sample1 = r#"{
            "cpu_name": "AMD Ryzen 9 9950X3D",
            "cpu_percent": 15.0,
            "net_rx_bytes": 1000000,
            "net_tx_bytes": 500000,
            "gpus": [
                {
                    "name": "AMD Radeon RX 7900 XTX",
                    "vendor": "Advanced Micro Devices, Inc.",
                    "vram_bytes": 25769803776
                }
            ],
            "top_processes": [
                {"pid": 101, "name": "Photoshop", "cpu_ms": 10000.0, "memory_mb": 2048},
                {"pid": 202, "name": "Illustrator", "cpu_ms": 5000.0, "memory_mb": 1024}
            ]
        }"#;
        let first = parse_windows_telemetry_json_with_gpu_probes(
            sample1,
            Vec::new(),
            Some(47),
            Some(&mut tracker),
            10.0,
            "2026-12-07T00:00:00Z".into(),
            16,
            vec![],
            false,
        )
        .unwrap();
        assert_eq!(first.net_rx_bytes_per_sec, Some(0));
        assert_eq!(first.net_tx_bytes_per_sec, Some(0));
        assert_eq!(first.primary_gpu.as_ref().unwrap().usage_percent, Some(47));

        // 2 seconds later: +204800 B rx (102400 B/s), +51200 B tx (25600 B/s),
        // Illustrator used +6400 ms CPU across 16 cores in 2000 ms => 6400 / 32000 = 20.0%
        let sample2 = r#"{
            "cpu_name": "AMD Ryzen 9 9950X3D",
            "cpu_percent": 28.0,
            "net_rx_bytes": 1204800,
            "net_tx_bytes": 551200,
            "gpus": [
                {
                    "name": "AMD Radeon RX 7900 XTX",
                    "vendor": "Advanced Micro Devices, Inc.",
                    "vram_bytes": 25769803776
                }
            ],
            "top_processes": [
                {"pid": 101, "name": "Photoshop", "cpu_ms": 11600.0, "memory_mb": 2048},
                {"pid": 202, "name": "Illustrator", "cpu_ms": 11400.0, "memory_mb": 1024}
            ]
        }"#;
        let second = parse_windows_telemetry_json_with_gpu_probes(
            sample2,
            Vec::new(),
            Some(53),
            Some(&mut tracker),
            12.0,
            "2026-12-07T00:00:02Z".into(),
            16,
            vec![],
            false,
        )
        .unwrap();
        assert_eq!(second.net_rx_bytes_per_sec, Some(102400));
        assert_eq!(second.net_tx_bytes_per_sec, Some(25600));
        assert_eq!(second.primary_gpu.as_ref().unwrap().usage_percent, Some(53));
        assert_eq!(second.top_processes[0].name, "Illustrator");
        assert!((second.top_processes[0].cpu_percent - 20.0).abs() < 0.05);
        assert_eq!(second.top_processes[1].name, "Photoshop");
        assert!((second.top_processes[1].cpu_percent - 5.0).abs() < 0.05);
    }

    #[test]
    fn parses_multi_disk_volumes_on_windows_and_macos_and_cpu_times_delta() {
        let win_json = r#"{
            "cpu_name": "AMD Ryzen 9 9950X3D2",
            "disks": [
                {"mount": "D:\\", "label": "软件", "total_bytes": 2000000000000, "free_bytes": 1200000000000, "is_system": false, "removable": false},
                {"mount": "C:\\", "label": "系统", "total_bytes": 800000000000, "free_bytes": 512000000000, "is_system": true, "removable": false},
                {"mount": "E:\\", "label": "素材盘", "total_bytes": 4000000000000, "free_bytes": 300000000000, "is_system": false, "removable": true}
            ]
        }"#;
        let snap = parse_windows_telemetry_json(
            win_json,
            "2026-12-08T00:00:00Z".into(),
            32,
            vec![],
            false,
        )
        .unwrap();
        assert_eq!(snap.disks.len(), 3);
        assert_eq!(snap.disks[0].mount, "C:");
        assert_eq!(snap.disks[0].label.as_deref(), Some("系统"));
        assert!(snap.disks[0].is_system);
        assert_eq!(snap.disks[1].mount, "D:");
        assert_eq!(snap.disks[1].label.as_deref(), Some("软件"));
        assert_eq!(snap.disks[2].mount, "E:");
        assert_eq!(snap.disks[2].used_percent, 93);
        assert!(snap.disks[2].removable);

        let mut tracker = WindowsTelemetryDeltaTracker::default();
        assert_eq!(tracker.sample_cpu_percent(1000, 1200, 300), None);
        // +700 idle, +800 kernel, +200 user => total 1000, busy 300 => 30%
        assert_eq!(tracker.sample_cpu_percent(1700, 2000, 500), Some(30));

        let mac_df = "\
Filesystem 1024-blocks Used Available Capacity Mounted on
/dev/disk3s1s1 971350180 12000000 101238180 11% /
/dev/disk3s5 971350180 845112000 101238180 90% /System/Volumes/Data
/dev/disk5s1 1953506646 500000000 1453506646 26% /Volumes/Samsung T7
";
        let mac_vols = parse_macos_df_volumes(mac_df);
        assert_eq!(mac_vols.len(), 2);
        assert_eq!(mac_vols[0].mount, "/System/Volumes/Data");
        assert!(mac_vols[0].is_system);
        assert_eq!(mac_vols[1].mount, "/Volumes/Samsung T7");
        assert_eq!(mac_vols[1].label.as_deref(), Some("Samsung T7"));
        assert!(mac_vols[1].removable);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_native_ffi_telemetry_abi_and_live_sample_work() {
        win_native::assert_abi_sizes();
        let snap = collect_system_health();
        assert_eq!(snap.platform, "windows");
        assert!(snap.memory_total_bytes.unwrap_or(0) > 0);
        assert!(!snap.disks.is_empty());
        assert!(snap.chip_name.is_some());
    }
}
