use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    let output = Command::new(program).args(args).output().ok()?;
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
    pub battery_percent: Option<u8>,
    #[serde(default)]
    pub battery_status: Option<u16>,
    #[serde(default)]
    pub top_processes: Vec<RawWindowsProcess>,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RawWindowsProcess {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub cpu_percent: f32,
    #[serde(default)]
    pub memory_mb: u32,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn parse_windows_telemetry_json(
    raw_json: &str,
    collected_at: String,
    cpu_cores: u32,
    running_creative_apps: Vec<DetectedCreativeApp>,
    process_probe_limited: bool,
) -> Option<SystemHealthSnapshot> {
    let parsed: RawWindowsTelemetry = serde_json::from_str(raw_json.trim()).ok()?;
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

    let disk_mount = parsed.disk_mount.unwrap_or_else(|| "C:".to_string());
    let disk_total_bytes = parsed.disk_total_bytes;
    let disk_available_bytes = parsed.disk_free_bytes;
    let disk_used_bytes = match (disk_total_bytes, disk_available_bytes) {
        (Some(t), Some(a)) => Some(t.saturating_sub(a)),
        _ => None,
    };
    let disk_used_percent = match (disk_total_bytes, disk_used_bytes) {
        (Some(t), Some(u)) if t > 0 => {
            Some(((u as f64 / t as f64) * 100.0).round().clamp(0.0, 100.0) as u8)
        }
        _ => None,
    };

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

    let top_processes = parsed
        .top_processes
        .into_iter()
        .take(5)
        .map(|p| {
            let lower = p.name.to_ascii_lowercase();
            let is_creative = CREATIVE_SIGNATURES
                .iter()
                .any(|sig| sig.patterns.iter().any(|pat| lower.contains(pat)));
            ProcessUsageEntry {
                name: p.name,
                cpu_percent: p.cpu_percent,
                memory_mb: p.memory_mb,
                is_creative,
            }
        })
        .collect();

    Some(SystemHealthSnapshot {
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
        battery_percent: parsed.battery_percent,
        power_source,
        charging_state,
        battery_remaining_text: None,
        battery_cycle_count: None,
        battery_health_percent: None,
        battery_temp_celsius: None,
        adapter_watts: None,
        thermal_state: "normal".to_string(),
        net_rx_bytes_per_sec: None,
        net_tx_bytes_per_sec: None,
        top_processes,
        running_creative_apps,
        process_probe_limited,
    })
}

#[cfg(target_os = "windows")]
fn collect_windows_system_health(
    collected_at: String,
    cpu_cores: u32,
    running_creative_apps: Vec<DetectedCreativeApp>,
    process_probe_limited: bool,
) -> Option<SystemHealthSnapshot> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const PS_TELEMETRY: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$cpuName = [Microsoft.Win32.Registry]::GetValue('HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0', 'ProcessorNameString', $null)
$cpu = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -Property PercentProcessorTime
$systemDrive = [Environment]::GetEnvironmentVariable('SystemDrive')
$disk = if ($systemDrive) { try { [IO.DriveInfo]::new($systemDrive + '\') } catch {} }
$memory = try {
  Add-Type -AssemblyName Microsoft.VisualBasic
  [Microsoft.VisualBasic.Devices.ComputerInfo]::new()
} catch {}
$power = try {
  Add-Type -AssemblyName System.Windows.Forms
  [Windows.Forms.SystemInformation]::PowerStatus
} catch {}
$hasBattery = $power -and -not ($power.BatteryChargeStatus -band [Windows.Forms.BatteryChargeStatus]::NoSystemBattery)
$pf = Get-CimInstance Win32_PageFileUsage -Property AllocatedBaseSize,CurrentUsage
$procs = @(Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 5 | ForEach-Object {
  @{ name = $_.ProcessName; cpu_percent = 0; memory_mb = [int]([math]::Round($_.WorkingSet64 / 1MB)) }
})
$out = @{
  cpu_name = $cpuName
  cpu_percent = if ($cpu -and $null -ne $cpu.PercentProcessorTime) { [double]$cpu.PercentProcessorTime } else { $null }
  mem_total_kb = if ($memory) { [uint64]($memory.TotalPhysicalMemory / 1KB) } else { $null }
  mem_free_kb = if ($memory) { [uint64]($memory.AvailablePhysicalMemory / 1KB) } else { $null }
  swap_total_mb = if ($pf) { [uint64](($pf | Measure-Object AllocatedBaseSize -Sum).Sum) } else { $null }
  swap_used_mb = if ($pf) { [uint64](($pf | Measure-Object CurrentUsage -Sum).Sum) } else { $null }
  disk_mount = $systemDrive
  disk_total_bytes = if ($disk -and $disk.IsReady) { [uint64]$disk.TotalSize } else { $null }
  disk_free_bytes = if ($disk -and $disk.IsReady) { [uint64]$disk.AvailableFreeSpace } else { $null }
  battery_percent = if ($hasBattery -and $power.BatteryLifePercent -ge 0 -and $power.BatteryLifePercent -le 1) {
    [int]($power.BatteryLifePercent * 100)
  } else { $null }
  battery_status = if ($hasBattery -and $power.PowerLineStatus -eq 'Online') { 2 }
    elseif ($hasBattery -and $power.PowerLineStatus -eq 'Offline') { 1 } else { $null }
  top_processes = $procs
}
$out | ConvertTo-Json -Compress -Depth 4
"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", PS_TELEMETRY])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_windows_telemetry_json(
        &text,
        collected_at,
        cpu_cores,
        running_creative_apps,
        process_probe_limited,
    )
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

        let (disk_mount, disk_parsed) = if let Some(parsed) =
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
}
