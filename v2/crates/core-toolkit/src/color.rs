use crate::ToolkitError;
use core_plugin::storage::{load_or_recover, save_state};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

const COLOR_SWATCHES_FILE: &str = "toolkit-colors.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorSwatch {
    pub id: String,
    pub label: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub hex: String,
    pub rgb_css: String,
    pub hsl_css: String,
    pub cmyk_css: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ColorPaletteState {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub swatches: Vec<ColorSwatch>,
}

fn default_schema() -> u32 {
    1
}

pub fn load_color_state(
    data_dir: &Path,
) -> Result<(ColorPaletteState, Option<PathBuf>), ToolkitError> {
    let (state, backup) =
        load_or_recover::<ColorPaletteState>(&data_dir.join(COLOR_SWATCHES_FILE))?;
    Ok((state, backup))
}

pub fn save_color_state(data_dir: &Path, state: &ColorPaletteState) -> Result<(), ToolkitError> {
    save_state(&data_dir.join(COLOR_SWATCHES_FILE), state)?;
    Ok(())
}

pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return (0, 0, (l * 100.0).round() as u8);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - rf).abs() < 1e-6 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-6 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    h *= 60.0;
    (
        h.round().rem_euclid(360.0) as u16,
        (s * 100.0).round().clamp(0.0, 100.0) as u8,
        (l * 100.0).round().clamp(0.0, 100.0) as u8,
    )
}

pub fn rgb_to_cmyk(r: u8, g: u8, b: u8) -> (u8, u8, u8, u8) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let k = 1.0 - rf.max(gf).max(bf);
    if (1.0 - k) < 1e-6 {
        return (0, 0, 0, 100);
    }
    let c = (1.0 - rf - k) / (1.0 - k);
    let m = (1.0 - gf - k) / (1.0 - k);
    let y = (1.0 - bf - k) / (1.0 - k);
    (
        (c * 100.0).round().clamp(0.0, 100.0) as u8,
        (m * 100.0).round().clamp(0.0, 100.0) as u8,
        (y * 100.0).round().clamp(0.0, 100.0) as u8,
        (k * 100.0).round().clamp(0.0, 100.0) as u8,
    )
}

pub fn make_swatch(r: u8, g: u8, b: u8, label: Option<&str>) -> ColorSwatch {
    let hex = format!("#{r:02X}{g:02X}{b:02X}");
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (c, m, y, k) = rgb_to_cmyk(r, g, b);
    ColorSwatch {
        id: format!("clr-{r:02x}{g:02x}{b:02x}"),
        label: label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&hex)
            .to_string(),
        r,
        g,
        b,
        hex,
        rgb_css: format!("rgb({r}, {g}, {b})"),
        hsl_css: format!("hsl({h}, {s}%, {l}%)"),
        cmyk_css: format!("C{c} M{m} Y{y} K{k}"),
        created_at: chrono::Utc::now().to_rfc3339(),
    }
}

pub fn parse_hex_color(raw: &str) -> Result<(u8, u8, u8), ToolkitError> {
    let s = raw.trim().trim_start_matches('#');
    if s.len() == 3 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut chars = s.chars();
        let r = u8::from_str_radix(&format!("{0}{0}", chars.next().unwrap()), 16).unwrap();
        let g = u8::from_str_radix(&format!("{0}{0}", chars.next().unwrap()), 16).unwrap();
        let b = u8::from_str_radix(&format!("{0}{0}", chars.next().unwrap()), 16).unwrap();
        return Ok((r, g, b));
    }
    if s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap();
        let g = u8::from_str_radix(&s[2..4], 16).unwrap();
        let b = u8::from_str_radix(&s[4..6], 16).unwrap();
        return Ok((r, g, b));
    }
    Err(ToolkitError::InvalidInput(
        "请输入有效的 HEX 颜色值（如 #007AFF）".to_string(),
    ))
}

/// Launches native OS Color Picker (macOS Color Panel eyedropper / Windows Forms ColorDialog).
pub fn pick_screen_color_macos() -> Result<Option<ColorSwatch>, ToolkitError> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("osascript")
            .args(["-e", "choose color default color {0, 31354, 65535}"])
            .output()?;
        if !output.status.success() {
            // User pressed Cancel (-128)
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let nums: Vec<u16> = text
            .split(',')
            .filter_map(|p| p.trim().parse::<u16>().ok())
            .collect();
        if nums.len() < 3 {
            return Err(ToolkitError::CommandFailed(format!(
                "无法解析系统取色结果：{text}"
            )));
        }
        let r = ((nums[0] as u32) * 255 / 65535) as u8;
        let g = ((nums[1] as u32) * 255 / 65535) as u8;
        let b = ((nums[2] as u32) * 255 / 65535) as u8;
        Ok(Some(make_swatch(r, g, b, None)))
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.ColorDialog
$dlg.FullOpen = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
  Write-Output ("{0},{1},{2}" -f $dlg.Color.R, $dlg.Color.G, $dlg.Color.B)
}
"#;
        let output = Command::new("powershell")
            .args(["-STA", "-NoProfile", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !output.status.success() {
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            return Ok(None);
        }
        let nums: Vec<u8> = text
            .split(',')
            .filter_map(|p| p.trim().parse::<u8>().ok())
            .collect();
        if nums.len() < 3 {
            return Err(ToolkitError::CommandFailed(format!(
                "无法解析系统取色结果：{text}"
            )));
        }
        Ok(Some(make_swatch(nums[0], nums[1], nums[2], None)))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err(ToolkitError::UnsupportedPlatform(
            "系统取色器当前支持 macOS 与 Windows".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_hex_rgb_hsl_and_cmyk_accurately() {
        let (r, g, b) = parse_hex_color("#007AFF").unwrap();
        let sw = make_swatch(r, g, b, Some("Apple Blue"));
        assert_eq!(sw.hex, "#007AFF");
        assert_eq!(sw.rgb_css, "rgb(0, 122, 255)");
        assert_eq!(sw.hsl_css, "hsl(211, 100%, 50%)");
        assert_eq!(sw.cmyk_css, "C100 M52 Y0 K0");

        let black = make_swatch(0, 0, 0, None);
        assert_eq!(black.cmyk_css, "C0 M0 Y0 K100");
    }
}
