use crate::ToolkitError;
use serde::{Deserialize, Serialize};
use std::path::Path;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisionScanResult {
    pub text: String,
    pub lines: Vec<String>,
    pub barcodes: Vec<String>,
    pub source_image: Option<String>,
    pub scanned_at: String,
}

#[cfg(target_os = "macos")]
const JXA_VISION_SCRIPT: &str = r#"
ObjC.import('Foundation');
ObjC.import('Vision');

function run(argv) {
  var path = argv[0];
  var url = $.NSURL.fileURLWithPath(path);
  var handler = $.VNImageRequestHandler.alloc.initWithURLOptions(url, $({}));

  var textReq = $.VNRecognizeTextRequest.alloc.init;
  textReq.recognitionLevel = 0; // VNRequestTextRecognitionLevelAccurate
  textReq.usesLanguageCorrection = true;
  textReq.recognitionLanguages = $(['zh-Hans', 'zh-Hant', 'en-US']);

  var barcodeReq = $.VNDetectBarcodesRequest.alloc.init;

  var err = Ref();
  var ok = handler.performRequestsError($([textReq, barcodeReq]), err);
  var lines = [];
  if (!ok) throw Error("Vision request failed: " + (err[0] ? ObjC.unwrap(err[0].localizedDescription) : "unknown error"));
  {
    var results = textReq.results;
    if (results) {
      var arr = [];
      for (var i = 0; i < results.count; i++) {
        var obs = results.objectAtIndex(i);
        var cands = obs.topCandidates(1);
        if (cands && cands.count > 0) {
          var s = ObjC.unwrap(cands.objectAtIndex(0).string);
          var box = obs.boundingBox;
          arr.push({ y: box.origin.y + box.size.height, x: box.origin.x, right: box.origin.x + box.size.width, height: box.size.height, text: s });
        }
      }
      // A continuous vertical gutter separates columns; within each column read successive rows.
      arr.sort(function(a, b) { return a.x - b.x; });
      var columns = [], column = [], right = 0;
      for (var j = 0; j < arr.length; j++) {
        var item = arr[j];
        if (column.length && item.x - right > Math.max(0.025, item.height)) {
          columns.push(column); column = [];
        }
        right = column.length ? Math.max(right, item.right) : item.right;
        column.push(item);
      }
      if (column.length) columns.push(column);
      columns.forEach(function(items) {
        items.sort(function(a,b) { return b.y - a.y || a.x - b.x; });
        var i = 0;
        while (i < items.length) {
          var first = items[i++], row = [first];
          while (i < items.length && first.y - items[i].y <= Math.min(first.height, items[i].height) * 0.45)
            row.push(items[i++]);
          row.sort(function(a,b) { return a.x - b.x; });
          row.forEach(function(line) { lines.push(line.text); });
        }
      });
    }
  }

  var barcodes = [];
  var bRes = barcodeReq.results;
  if (bRes) {
    for (var k = 0; k < bRes.count; k++) {
      var bObs = bRes.objectAtIndex(k);
      var payload = bObs.payloadStringValue;
      if (payload) {
        barcodes.push(ObjC.unwrap(payload));
      }
    }
  }

  return JSON.stringify({ lines: lines, barcodes: barcodes });
}
"#;

#[cfg(any(target_os = "macos", target_os = "windows"))]
#[derive(Deserialize)]
struct RawJxaVisionOut {
    #[serde(default)]
    lines: Vec<String>,
    #[serde(default)]
    barcodes: Vec<String>,
}

#[cfg(target_os = "windows")]
const WIN_OCR_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Storage.StorageFile, Windows.Storage, ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder, Windows.Graphics.Imaging, ContentType=WindowsRuntime]
$null = [Windows.Media.Ocr.OcrEngine, Windows.Foundation, ContentType=WindowsRuntime]
function Await($WinRtTask, $ResultType) {
  $asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
  })[0].MakeGenericMethod($ResultType)
  $netTask = $asTask.Invoke($null, @($WinRtTask))
  $netTask.Wait(-1) | Out-Null
  return $netTask.Result
}
$imagePath = $env:CT_OCR_IMAGE
# WinRT accepts DOS and UNC paths, whereas Rust canonicalize returns verbatim paths.
if ($imagePath.StartsWith('\\?\UNC\', [StringComparison]::OrdinalIgnoreCase)) {
  $imagePath = '\\' + $imagePath.Substring(8)
} elseif ($imagePath.StartsWith('\\?\')) {
  $imagePath = $imagePath.Substring(4)
}
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($imagePath)) ([Windows.Storage.StorageFile])
$stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
if (-not $engine) { throw "未安装 Windows 离线 OCR 语言包，请在系统设置→语言中添加中文或英文识别包" }
$res = Await ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
$lines = @($res.Lines | ForEach-Object { $_.Text })
@{ lines = $lines; barcodes = @() } | ConvertTo-Json -Compress
"#;

/// Runs native macOS Apple Vision offline OCR (Simplified/Traditional Chinese + English)
/// and QR/Barcode detection on an existing image file.
pub fn recognize_image_with_vision(image_path: &Path) -> Result<VisionScanResult, ToolkitError> {
    if !image_path.is_file() {
        return Err(ToolkitError::InvalidInput(format!(
            "图片文件不存在：{}",
            image_path.display()
        )));
    }

    #[cfg(target_os = "macos")]
    {
        let output = Command::new("/usr/bin/osascript")
            .args(["-l", "JavaScript", "-e", JXA_VISION_SCRIPT])
            .arg(image_path.canonicalize()?)
            .output()?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(ToolkitError::CommandFailed(format!(
                "macOS Vision 识别失败：{err}"
            )));
        }

        let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let parsed: RawJxaVisionOut = serde_json::from_str(&raw)
            .map_err(|e| ToolkitError::CommandFailed(format!("无法解析 Vision 输出：{e}")))?;
        let text = parsed.lines.join("\n");
        Ok(VisionScanResult {
            text,
            lines: parsed.lines,
            barcodes: parsed.barcodes,
            source_image: Some(image_path.display().to_string()),
            scanned_at: chrono::Utc::now().to_rfc3339(),
        })
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let canonical = image_path.canonicalize()?;
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", WIN_OCR_SCRIPT])
            .env("CT_OCR_IMAGE", &canonical)
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(ToolkitError::CommandFailed(format!(
                "Windows 离线 OCR 识别失败：{err}"
            )));
        }
        let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let parsed: RawJxaVisionOut = serde_json::from_str(&raw)
            .map_err(|e| ToolkitError::CommandFailed(format!("无法解析 OCR 输出：{e}")))?;
        let text = parsed.lines.join("\n");
        Ok(VisionScanResult {
            text,
            lines: parsed.lines,
            barcodes: parsed.barcodes,
            source_image: Some(image_path.display().to_string()),
            scanned_at: chrono::Utc::now().to_rfc3339(),
        })
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err(ToolkitError::UnsupportedPlatform(
            "离线 OCR 当前支持 macOS 与 Windows".to_string(),
        ))
    }
}

/// Captures an interactive region screenshot via macOS `screencapture -i` and runs Vision OCR + QR scan.
pub fn capture_screen_and_ocr() -> Result<Option<VisionScanResult>, ToolkitError> {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGPreflightScreenCaptureAccess() -> bool;
            fn CGRequestScreenCaptureAccess() -> bool;
        }
        // Called only in response to the user's interactive screenshot action.
        if !unsafe { CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() } {
            return Err(ToolkitError::CommandFailed("请在系统设置 → 隐私与安全性 → 屏幕录制（屏幕与系统音频录制）中允许创作工具箱，再重新打开应用。".into()));
        }
        use std::os::unix::fs::PermissionsExt;
        let capture = tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()?;
        let tmp_png = capture.path().join("selection.png");
        let output = Command::new("/usr/sbin/screencapture")
            .args(["-i", "-x"])
            .arg(&tmp_png)
            .output()?;
        if !output.status.success() && !output.stderr.is_empty() {
            return Err(ToolkitError::CommandFailed(format!(
                "截屏失败：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        if !tmp_png.is_file() {
            return Ok(None);
        }
        if !output.status.success() {
            return Err(ToolkitError::CommandFailed("截屏未完成".into()));
        }
        let mut result = recognize_image_with_vision(&tmp_png)?;
        result.source_image = None;
        Ok(Some(result))
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let capture = tempfile::Builder::new().prefix("ct-ocr-").tempdir()?;
        let tmp_png = capture.path().join("clipboard.png");
        let snip_and_wait_script = r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System.Runtime.InteropServices;
public static class CtWinClip {
    [DllImport("user32.dll")]
    public static extern uint GetClipboardSequenceNumber();
}
"@

$beforeSeq = [CtWinClip]::GetClipboardSequenceNumber()
$launched = $false
try {
  Start-Process 'ms-screenclip:'
  $launched = $true
} catch {
  $launched = $false
}

$img = $null
if ($launched) {
  $deadline = [DateTime]::UtcNow.AddSeconds(25)
  while ([DateTime]::UtcNow -lt $deadline) {
    Start-Sleep -Milliseconds 150
    if ([CtWinClip]::GetClipboardSequenceNumber() -ne $beforeSeq) {
      Start-Sleep -Milliseconds 120
      $candidate = [System.Windows.Forms.Clipboard]::GetImage()
      if ($null -ne $candidate) {
        $img = $candidate
        break
      }
    }
  }
}

if ($null -eq $img) {
  $existing = [System.Windows.Forms.Clipboard]::GetImage()
  if (-not $launched -and $null -ne $existing) {
    $img = $existing
  } else {
    exit 3
  }
}

$img.Save($env:CT_OCR_OUT, [System.Drawing.Imaging.ImageFormat]::Png)
$img.Dispose()
"#;
        let status = Command::new("powershell")
            .args(["-STA", "-NoProfile", "-Command", snip_and_wait_script])
            .env("CT_OCR_OUT", &tmp_png)
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if status.code() == Some(3) || !tmp_png.is_file() {
            // User pressed Esc / cancelled Windows snip overlay without capturing a region.
            return Ok(None);
        }
        let mut result = recognize_image_with_vision(&tmp_png)?;
        result.source_image = None;
        Ok(Some(result))
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err(ToolkitError::UnsupportedPlatform(
            "截屏识别当前支持 macOS 与 Windows".to_string(),
        ))
    }
}
