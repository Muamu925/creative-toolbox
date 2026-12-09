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

/// Parses a comma-separated `"R,G,B"` string returned by platform color pickers.
pub fn parse_rgb_triplet(raw: &str) -> Option<(u8, u8, u8)> {
    let nums: Vec<u8> = raw
        .trim()
        .split(',')
        .filter_map(|p| p.trim().parse::<u8>().ok())
        .collect();
    if nums.len() >= 3 {
        Some((nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

/// Launches native OS Screen Color Picker (macOS Color Panel eyedropper / Windows DPI-aware screen pixel eyedropper).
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
        let script = r##"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;

public static class CtDpi {
    [DllImport("user32.dll")]
    private static extern bool SetProcessDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]
    private static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]
    private static extern bool GetPhysicalCursorPos(out Point point);

    public static void UsePerMonitorPixels() {
        var perMonitorV2 = new IntPtr(-4);
        SetProcessDpiAwarenessContext(perMonitorV2);
        // PowerShell can already have a process DPI context. Override its picker thread.
        if (SetThreadDpiAwarenessContext(perMonitorV2) == IntPtr.Zero)
            throw new InvalidOperationException("Could not select the per-monitor DPI context");
    }

    public static Point CursorPixels() {
        Point point;
        return GetPhysicalCursorPos(out point) ? point : Cursor.Position;
    }
}

public class CtEyedropperForm : Form {
    private readonly Bitmap _screen;
    private readonly Rectangle _captureBounds;
    private Point _cursor;
    public Color? PickedColor { get; private set; }

    public CtEyedropperForm(Bitmap screen, Rectangle bounds) {
        _screen = screen;
        _captureBounds = bounds;
        this.AutoScaleMode = AutoScaleMode.None;
        this.FormBorderStyle = FormBorderStyle.None;
        this.StartPosition = FormStartPosition.Manual;
        this.Bounds = bounds;
        this.TopMost = true;
        this.ShowInTaskbar = false;
        this.DoubleBuffered = true;
        this.Cursor = Cursors.Cross;
        this.KeyPreview = true;
        _cursor = CapturePoint();
    }

    private Point CapturePoint() {
        Point p = CtDpi.CursorPixels();
        return new Point(p.X - _captureBounds.Left, p.Y - _captureBounds.Top);
    }

    protected override void OnMouseMove(MouseEventArgs e) {
        _cursor = CapturePoint();
        this.Invalidate();
    }

    protected override void OnMouseDown(MouseEventArgs e) {
        if (e.Button == MouseButtons.Left) {
            Point p = CapturePoint();
            int x = Math.Max(0, Math.Min(_screen.Width - 1, p.X));
            int y = Math.Max(0, Math.Min(_screen.Height - 1, p.Y));
            PickedColor = _screen.GetPixel(x, y);
            this.DialogResult = DialogResult.OK;
            this.Close();
        } else {
            this.DialogResult = DialogResult.Cancel;
            this.Close();
        }
    }

    protected override void OnKeyDown(KeyEventArgs e) {
        if (e.KeyCode == Keys.Escape) {
            this.DialogResult = DialogResult.Cancel;
            this.Close();
        }
    }

    protected override void OnPaint(PaintEventArgs e) {
        e.Graphics.DrawImageUnscaled(_screen, 0, 0);
        int x = Math.Max(0, Math.Min(_screen.Width - 1, _cursor.X));
        int y = Math.Max(0, Math.Min(_screen.Height - 1, _cursor.Y));
        Color c = _screen.GetPixel(x, y);
        string hex = string.Format("#{0:X2}{1:X2}{2:X2}", c.R, c.G, c.B);
        int bx = x + 22;
        int by = y + 22;
        if (bx + 178 > this.Width) bx = x - 196;
        if (by + 62 > this.Height) by = y - 78;

        using (var bg = new SolidBrush(Color.FromArgb(228, 22, 24, 30)))
        using (var border = new Pen(Color.FromArgb(140, 255, 255, 255), 1.2f))
        using (var swatch = new SolidBrush(c))
        using (var titleFont = new Font("Consolas", 11f, FontStyle.Bold))
        using (var subFont = new Font("Segoe UI", 8.5f, FontStyle.Regular))
        {
            var rect = new Rectangle(bx, by, 174, 54);
            e.Graphics.FillRectangle(bg, rect);
            e.Graphics.DrawRectangle(border, rect);
            e.Graphics.FillRectangle(swatch, new Rectangle(bx + 10, by + 10, 34, 34));
            e.Graphics.DrawRectangle(Pens.White, new Rectangle(bx + 10, by + 10, 34, 34));
            e.Graphics.DrawString(hex, titleFont, Brushes.White, bx + 52, by + 9);
            e.Graphics.DrawString(string.Format("RGB {0},{1},{2}", c.R, c.G, c.B), subFont, Brushes.LightGray, bx + 52, by + 30);
        }
    }
}
"@ -ReferencedAssemblies System.Windows.Forms,System.Drawing

try {
  [CtDpi]::UsePerMonitorPixels()
  $vs = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $bmp = New-Object System.Drawing.Bitmap($vs.Width, $vs.Height)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($vs.Left, $vs.Top, 0, 0, $bmp.Size)
  $g.Dispose()
  $form = New-Object CtEyedropperForm($bmp, $vs)
  $res = $form.ShowDialog()
  $picked = $form.PickedColor
  $form.Dispose()
  $bmp.Dispose()
  if ($res -eq [System.Windows.Forms.DialogResult]::OK -and $null -ne $picked) {
    Write-Output ("{0},{1},{2}" -f $picked.R, $picked.G, $picked.B)
  }
} catch {
  $dlg = New-Object System.Windows.Forms.ColorDialog
  $dlg.FullOpen = $true
  if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    Write-Output ("{0},{1},{2}" -f $dlg.Color.R, $dlg.Color.G, $dlg.Color.B)
  }
}
"##;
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
        let Some((r, g, b)) = parse_rgb_triplet(&text) else {
            return Err(ToolkitError::CommandFailed(format!(
                "无法解析系统取色结果：{text}"
            )));
        };
        Ok(Some(make_swatch(r, g, b, None)))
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
        assert_eq!(parse_rgb_triplet("255, 107, 0\r\n"), Some((255, 107, 0)));
        assert_eq!(parse_rgb_triplet("invalid"), None);
    }
}
