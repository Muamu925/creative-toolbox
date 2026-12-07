use crate::catalog::{default_runtime_specs, RuntimesState};
use crate::detector::{detect_runtime, find_in_path, is_executable};
use crate::downloader::compute_sha256;
use crate::RuntimeError;
use core_plugin::{CliAction, InputMode, Permission, PluginActionSpec, PluginRecord};
use image::ImageDecoder;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use std::time::Instant;

const MAX_PREVIEW_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileExecutionResult {
    pub input_path: Option<PathBuf>,
    pub output_path: Option<PathBuf>,
    pub success: bool,
    pub duration_ms: u128,
    pub output_bytes: Option<u64>,
    pub stdout: String,
    pub stderr: String,
    pub preview_kind: Option<String>,
    pub preview_content: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginRunReport {
    pub plugin_id: String,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub total_duration_ms: u128,
    #[serde(default)]
    pub cancelled: bool,
    pub items: Vec<FileExecutionResult>,
}

fn value_to_arg_string(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

pub fn resolve_args(
    template: &[String],
    input: Option<&Path>,
    output: Option<&Path>,
    output_dir: Option<&Path>,
    config: &Map<String, Value>,
) -> Vec<String> {
    let input_str = input
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let input_stem = input
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let output_str = output
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let output_dir_str = output_dir
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    template
        .iter()
        .map(|token| {
            let mut resolved = String::new();
            let mut rest = token.as_str();
            while let Some((prefix, after)) = rest.split_once("{{") {
                resolved.push_str(prefix);
                let Some((key, tail)) = after.split_once("}}") else {
                    resolved.push_str("{{");
                    rest = after;
                    break;
                };
                match key {
                    "input" => resolved.push_str(&input_str),
                    "input_stem" => resolved.push_str(&input_stem),
                    "output" => resolved.push_str(&output_str),
                    "output_dir" => resolved.push_str(&output_dir_str),
                    _ => match key.strip_prefix("config.").and_then(|k| config.get(k)) {
                        Some(v) => resolved.push_str(&value_to_arg_string(v)),
                        None => resolved.push_str(&format!("{{{{{key}}}}}")),
                    },
                }
                rest = tail;
            }
            resolved.push_str(rest);
            resolved
        })
        .collect()
}

fn compute_output_path(
    input: &Path,
    output_suffix: Option<&str>,
    config: &Map<String, Value>,
) -> Option<PathBuf> {
    let suffix = output_suffix?;
    let stem = input.file_stem()?.to_string_lossy();
    let base_dir = config
        .get("output_dir")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            input
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        });

    let mut candidate = base_dir.join(format!("{stem}{suffix}"));
    if candidate == input {
        candidate = base_dir.join(format!("{stem}-out{suffix}"));
    }
    Some(candidate)
}

fn merge_config(
    base: &Map<String, Value>,
    override_cfg: Option<&Map<String, Value>>,
) -> Map<String, Value> {
    let mut merged = base.clone();
    if let Some(ov) = override_cfg {
        for (k, v) in ov {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged
}

pub fn run_cli_plugin(
    record: &PluginRecord,
    input_files: &[PathBuf],
    config_override: Option<&Map<String, Value>>,
    runtimes_state: &RuntimesState,
    runtimes_dir: &Path,
) -> Result<PluginRunReport, RuntimeError> {
    run_cli_plugin_controlled(
        record,
        input_files,
        config_override,
        runtimes_state,
        runtimes_dir,
        &RunControl::default(),
        |_, _, _| {},
    )
}

pub struct RunControl {
    pub cancelled: AtomicBool,
    pub timeout: Duration,
}

impl Default for RunControl {
    fn default() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            timeout: Duration::from_secs(120),
        }
    }
}

pub fn run_cli_plugin_controlled(
    record: &PluginRecord,
    input_files: &[PathBuf],
    config_override: Option<&Map<String, Value>>,
    runtimes_state: &RuntimesState,
    runtimes_dir: &Path,
    control: &RunControl,
    mut progress: impl FnMut(usize, usize, &FileExecutionResult),
) -> Result<PluginRunReport, RuntimeError> {
    if !record.enabled {
        return Err(RuntimeError::Disabled);
    }
    record
        .manifest
        .validate()
        .map_err(|e| RuntimeError::InvalidInput(e.to_string()))?;
    let Some(PluginActionSpec::Cli(cli)) = &record.manifest.action else {
        return Err(RuntimeError::UnsupportedAction(record.manifest.id.clone()));
    };
    let config = merge_config(&record.config, config_override);
    record
        .manifest
        .validate_config(&config)
        .map_err(|e| RuntimeError::InvalidInput(e.to_string()))?;
    let builtin = matches!(
        cli.binary.as_str(),
        "builtin:vtracer" | "builtin:image-inspect" | "builtin:image-convert"
    );
    let dynamic_convert_suffix = match config
        .get("target_format")
        .and_then(Value::as_str)
        .unwrap_or("webp")
    {
        "jpg" | "jpeg" => ".converted.jpg",
        "png" => ".converted.png",
        _ => ".converted.webp",
    };
    let suffix = match cli.binary.as_str() {
        "builtin:image-inspect"
            if !config
                .get("write_json_report")
                .and_then(Value::as_bool)
                .unwrap_or(false) =>
        {
            None
        }
        "builtin:image-inspect" => Some(cli.output_suffix.as_deref().unwrap_or(".inspect.json")),
        "builtin:vtracer" => Some(cli.output_suffix.as_deref().unwrap_or(".svg")),
        "builtin:image-convert" => Some(dynamic_convert_suffix),
        _ => cli.output_suffix.as_deref(),
    };
    for (needed, permission, label) in [
        (
            cli.input_mode != InputMode::None || builtin,
            Permission::FsRead,
            "fs.read",
        ),
        (suffix.is_some(), Permission::FsWrite, "fs.write"),
        (!builtin, Permission::ProcessSpawn, "process.spawn"),
    ] {
        if needed && !record.manifest.permissions.contains(&permission) {
            return Err(RuntimeError::PermissionDenied(label));
        }
    }
    if let Some(dir) = suffix
        .and(config.get("output_dir"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let path = Path::new(dir);
        if !path.is_absolute()
            || path
                .components()
                .any(|c| c == std::path::Component::ParentDir)
        {
            return Err(RuntimeError::InvalidInput("输出目录须为绝对路径".into()));
        }
    }
    if cli.input_mode == InputMode::None && (builtin || suffix.is_some()) {
        return Err(RuntimeError::InvalidInput("此操作需要输入文件".into()));
    }
    let inputs: Vec<Option<&Path>> = match cli.input_mode {
        InputMode::None => vec![None],
        _ if input_files.is_empty() => return Err(RuntimeError::MissingInputFiles),
        InputMode::SingleFile => vec![Some(input_files[0].as_path())],
        InputMode::MultiFile if input_files.len() <= 256 => {
            input_files.iter().map(|p| Some(p.as_path())).collect()
        }
        _ => return Err(RuntimeError::InvalidInput("每批最多处理 256 个文件".into())),
    };

    let external = if builtin {
        None
    } else {
        let path = resolve_external_binary(&cli.binary, runtimes_state, runtimes_dir)
            .ok_or_else(|| RuntimeError::BinaryNotFound(cli.binary.clone()))?;
        Some((
            path,
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?,
        ))
    };
    let started = Instant::now();
    let total = inputs.len();
    let mut items = Vec::with_capacity(total);
    let mut preview_budget: usize = 4 * 1024 * 1024;
    for input in inputs {
        if control.cancelled.load(Ordering::Relaxed) {
            break;
        }
        let mut result = execute_single(cli, input, suffix, &config, external.as_ref(), control);
        if let Some(content) = &result.preview_content {
            if content.len() > preview_budget {
                result.preview_content = None;
                result.preview_kind = None;
            } else {
                preview_budget -= content.len();
            }
        }
        progress(items.len() + 1, total, &result);
        items.push(result);
    }
    let cancelled = control.cancelled.load(Ordering::Relaxed);

    let succeeded = items.iter().filter(|i| i.success).count();
    let failed = items.len() - succeeded;

    Ok(PluginRunReport {
        plugin_id: record.manifest.id.clone(),
        cancelled,
        total: items.len(),
        succeeded,
        failed,
        total_duration_ms: started.elapsed().as_millis(),
        items,
    })
}

fn execute_single(
    cli: &CliAction,
    input: Option<&Path>,
    suffix: Option<&str>,
    config: &Map<String, Value>,
    external: Option<&(PathBuf, tokio::runtime::Runtime)>,
    control: &RunControl,
) -> FileExecutionResult {
    let started = Instant::now();
    if input.is_some_and(|p| !p.is_file()) {
        return failed_item(
            input.map(Path::to_owned),
            None,
            started,
            "输入文件不存在或不是普通文件",
        );
    }
    let target = input.and_then(|p| compute_output_path(p, suffix, config));
    let stage = match &target {
        Some(path) => {
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            match fs::create_dir_all(parent).and_then(|_| {
                tempfile::Builder::new()
                    .prefix(".ct-output-")
                    .tempdir_in(parent)
            }) {
                Ok(dir) => Some(dir),
                Err(e) => {
                    return failed_item(input.map(Path::to_owned), None, started, &e.to_string())
                }
            }
        }
        None => None,
    };
    let staged = stage
        .as_ref()
        .zip(target.as_ref())
        .map(|(dir, path)| dir.path().join(path.file_name().unwrap()));
    let mut result = match cli.binary.as_str() {
        "builtin:vtracer" => run_builtin_vtracer(input, staged.as_deref(), config, started),
        "builtin:image-inspect" => {
            run_builtin_image_inspect(input, staged.as_deref(), config, started)
        }
        "builtin:image-convert" => {
            run_builtin_image_convert(input, staged.as_deref(), config, started)
        }
        _ => {
            let (binary, runtime) = external.expect("resolved external runtime");
            let args = resolve_args(
                &cli.args_template,
                input,
                staged.as_deref(),
                staged.as_deref().and_then(Path::parent),
                config,
            );
            // When a value occupies the leading argument position, it must not become an option.
            if cli.args_template.iter().zip(&args).any(|(template, arg)| {
                template.starts_with("{{") && arg.starts_with('-') && arg.parse::<f64>().is_err()
            }) {
                return failed_item(
                    input.map(Path::to_owned),
                    None,
                    started,
                    "参数值不能作为命令行选项",
                );
            }
            match runtime.block_on(crate::process::capture(
                binary,
                &args,
                control.timeout,
                &control.cancelled,
            )) {
                Ok((status, stdout, stderr)) => FileExecutionResult {
                    input_path: input.map(Path::to_owned),
                    output_path: None,
                    success: status.success(),
                    duration_ms: started.elapsed().as_millis(),
                    output_bytes: None,
                    stdout,
                    stderr: if !status.success() && stderr.is_empty() {
                        format!("进程退出状态：{status}")
                    } else {
                        stderr
                    },
                    preview_kind: None,
                    preview_content: None,
                },
                Err(err) => failed_item(input.map(Path::to_owned), None, started, &err.to_string()),
            }
        }
    };
    result.output_path = None;
    if result.success {
        if let (Some(staged), Some(target)) = (staged, target) {
            if control.cancelled.load(Ordering::Relaxed) {
                return failed_item(input.map(Path::to_owned), None, started, "任务已取消");
            }
            match publish_output(staged, &target, suffix.unwrap()) {
                Ok(path) => {
                    result.output_bytes = fs::metadata(&path).ok().map(|m| m.len());
                    if cli.binary == "builtin:vtracer" {
                        result.stdout = format!("已生成矢量 SVG：{}", path.display());
                    }
                    result.output_path = Some(path);
                }
                Err(err) => {
                    return failed_item(
                        input.map(Path::to_owned),
                        None,
                        started,
                        &format!("发布输出失败：{err}"),
                    )
                }
            }
        }
    }
    result
}

fn publish_output(staged: PathBuf, target: &Path, suffix: &str) -> io::Result<PathBuf> {
    let meta = fs::symlink_metadata(&staged)?;
    if !meta.is_file() || core_plugin::storage::is_link(&meta) {
        return Err(io::Error::other("引擎输出须为普通文件"));
    }
    let mut temp = tempfile::TempPath::try_from_path(staged)?;
    let name = target.file_name().unwrap().to_string_lossy();
    let stem = name.strip_suffix(suffix).unwrap_or(&name);
    let mut candidate = target.to_owned();
    for n in 2..=10001 {
        match temp.persist_noclobber(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.error.kind() == io::ErrorKind::AlreadyExists => temp = err.path,
            Err(err) => return Err(err.error),
        }
        candidate = target.with_file_name(format!("{stem}-{n}{suffix}"));
    }
    Err(io::Error::other("输出目录中重名文件过多"))
}

fn run_builtin_vtracer(
    input: Option<&Path>,
    output: Option<&Path>,
    config: &Map<String, Value>,
    started: Instant,
) -> FileExecutionResult {
    let Some(in_path) = input else {
        return failed_item(None, None, started, "缺少输入图像文件");
    };
    let out_path = output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| in_path.with_extension("svg"));

    let preset_name = config
        .get("preset")
        .and_then(|v| v.as_str())
        .unwrap_or("poster");
    let preset = match preset_name {
        "binary" | "bw" => vtracer::Preset::Bw,
        "photo" => vtracer::Preset::Photo,
        _ => vtracer::Preset::Poster,
    };

    let mut vt_cfg = vtracer::Config::from_preset(preset);
    if let Some(color_mode) = config.get("color_mode").and_then(|v| v.as_str()) {
        vt_cfg.color_mode = match color_mode {
            "binary" => vtracer::ColorMode::Binary,
            _ => vtracer::ColorMode::Color,
        };
    }
    if let Some(speckle) = config.get("filter_speckle").and_then(|v| v.as_u64()) {
        vt_cfg.filter_speckle = speckle.min(65535) as usize;
    }
    if let Some(precision) = config.get("color_precision").and_then(|v| v.as_i64()) {
        vt_cfg.color_precision = precision.clamp(1, 8) as i32;
    }
    if let Some(diff) = config.get("layer_difference").and_then(|v| v.as_i64()) {
        vt_cfg.layer_difference = diff.clamp(0, 128) as i32;
    }

    match convert_svg(in_path, &out_path, vt_cfg) {
        Ok(()) => {
            let bytes = fs::metadata(&out_path).ok().map(|m| m.len());
            let preview_content = bytes
                .filter(|n| *n <= MAX_PREVIEW_BYTES as u64)
                .and_then(|_| {
                    let mut svg = String::new();
                    fs::File::open(&out_path)
                        .ok()?
                        .take(MAX_PREVIEW_BYTES as u64 + 1)
                        .read_to_string(&mut svg)
                        .ok()?;
                    (svg.len() <= MAX_PREVIEW_BYTES).then_some(svg)
                });

            FileExecutionResult {
                input_path: Some(in_path.to_path_buf()),
                output_path: Some(out_path.clone()),
                success: true,
                duration_ms: started.elapsed().as_millis(),
                output_bytes: bytes,
                stdout: format!(
                    "已生成矢量 SVG：{}（{} 字节）",
                    out_path.display(),
                    bytes.unwrap_or(0)
                ),
                stderr: String::new(),
                preview_kind: preview_content.as_ref().map(|_| "svg".to_string()),
                preview_content,
            }
        }
        Err(err) => failed_item(
            Some(in_path.to_path_buf()),
            Some(out_path),
            started,
            &format!("VTracer 转换失败：{err}"),
        ),
    }
}

fn convert_svg(input: &Path, output: &Path, config: vtracer::Config) -> Result<(), String> {
    let decoder = image::ImageReader::open(input)
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 32_000_000 {
        return Err("追踪图像须为 1 至 3200 万像素".into());
    }
    let pixels = image::DynamicImage::from_decoder(decoder)
        .map_err(|e| e.to_string())?
        .into_rgba8()
        .into_raw();
    let svg = vtracer::convert(
        visioncortex::ColorImage {
            pixels,
            width: width as usize,
            height: height as usize,
        },
        config,
    )?;
    let mut writer = io::BufWriter::new(fs::File::create_new(output).map_err(|e| e.to_string())?);
    write!(writer, "{svg}")
        .and_then(|_| writer.flush())
        .map_err(|e| e.to_string())
}

fn run_builtin_image_convert(
    input: Option<&Path>,
    output: Option<&Path>,
    config: &Map<String, Value>,
    started: Instant,
) -> FileExecutionResult {
    let (Some(in_path), Some(out_path)) = (input, output) else {
        return failed_item(
            input.map(Path::to_owned),
            None,
            started,
            "缺少输入或输出路径",
        );
    };
    let in_size = fs::metadata(in_path).map(|m| m.len()).unwrap_or(0);
    let mut img = match image::open(in_path) {
        Ok(i) => i,
        Err(err) => {
            return failed_item(
                Some(in_path.to_path_buf()),
                None,
                started,
                &format!("无法解码图像：{err}"),
            );
        }
    };

    let (orig_w, orig_h) = (img.width(), img.height());
    let max_width = config.get("max_width").and_then(Value::as_u64).unwrap_or(0) as u32;
    if max_width > 0 && orig_w > max_width {
        let new_h = ((orig_h as f64) * (max_width as f64 / orig_w as f64))
            .round()
            .max(1.0) as u32;
        img = img.resize(max_width, new_h, image::imageops::FilterType::Lanczos3);
    }

    let fmt = config
        .get("target_format")
        .and_then(Value::as_str)
        .unwrap_or("webp");
    let jpeg_quality = config
        .get("jpeg_quality")
        .and_then(Value::as_u64)
        .unwrap_or(85)
        .clamp(50, 100) as u8;

    let write_res: Result<(), String> = match fmt {
        "jpg" | "jpeg" => fs::File::create(out_path)
            .map_err(|e| e.to_string())
            .and_then(|mut file| {
                let mut enc =
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, jpeg_quality);
                enc.encode_image(&img.to_rgb8()).map_err(|e| e.to_string())
            }),
        "png" => img
            .save_with_format(out_path, image::ImageFormat::Png)
            .map_err(|e| e.to_string()),
        _ => img
            .save_with_format(out_path, image::ImageFormat::WebP)
            .map_err(|e| e.to_string()),
    };

    if let Err(err) = write_res {
        return failed_item(
            Some(in_path.to_path_buf()),
            None,
            started,
            &format!("写出目标图像失败：{err}"),
        );
    }

    let out_size = fs::metadata(out_path).map(|m| m.len()).unwrap_or(0);
    let summary = format!(
        "已转换 {}×{} → {}×{}（{}，{} B → {} B）",
        orig_w,
        orig_h,
        img.width(),
        img.height(),
        fmt.to_ascii_uppercase(),
        in_size,
        out_size
    );
    FileExecutionResult {
        input_path: Some(in_path.to_path_buf()),
        output_path: Some(out_path.to_path_buf()),
        success: true,
        duration_ms: started.elapsed().as_millis(),
        output_bytes: Some(out_size),
        stdout: summary,
        stderr: String::new(),
        preview_kind: None,
        preview_content: None,
    }
}

fn run_builtin_image_inspect(
    input: Option<&Path>,
    output: Option<&Path>,
    config: &Map<String, Value>,
    started: Instant,
) -> FileExecutionResult {
    let Some(in_path) = input else {
        return failed_item(None, None, started, "缺少输入图像文件");
    };

    let include_sha = config
        .get("include_sha256")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let write_report = config
        .get("write_json_report")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let meta = match fs::metadata(in_path) {
        Ok(m) => m,
        Err(err) => {
            return failed_item(
                Some(in_path.to_path_buf()),
                None,
                started,
                &format!("读取文件元信息失败：{err}"),
            );
        }
    };

    let decoder = match image::ImageReader::open(in_path)
        .map_err(image::ImageError::IoError)
        .and_then(|reader| reader.into_decoder())
    {
        Ok(img) => img,
        Err(err) => {
            return failed_item(
                Some(in_path.to_path_buf()),
                None,
                started,
                &format!("无法解析图像文件：{err}"),
            );
        }
    };

    let sha256 = if include_sha {
        match compute_sha256(in_path) {
            Ok(sha) => Some(sha),
            Err(e) => return failed_item(Some(in_path.to_owned()), None, started, &e.to_string()),
        }
    } else {
        None
    };

    let (width, height) = decoder.dimensions();
    let color = decoder.color_type();
    let report = serde_json::json!({
        "file_name": in_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        "path": in_path.to_string_lossy().to_string(),
        "width": width,
        "height": height,
        "aspect_ratio": format!("{:.3}", width as f64 / height.max(1) as f64),
        "color_type": format!("{:?}", color),
        "file_bytes": meta.len(),
        "sha256": sha256,
    });
    let pretty = serde_json::to_string_pretty(&report).unwrap_or_default();

    let mut written_path = None;
    let mut written_bytes = None;
    if write_report {
        let out_path = output
            .map(Path::to_path_buf)
            .unwrap_or_else(|| in_path.with_extension("inspect.json"));
        if let Err(err) = fs::write(&out_path, &pretty) {
            return failed_item(
                Some(in_path.to_path_buf()),
                Some(out_path),
                started,
                &format!("写入报告失败：{err}"),
            );
        }
        written_bytes = Some(pretty.len() as u64);
        written_path = Some(out_path);
    }

    FileExecutionResult {
        input_path: Some(in_path.to_path_buf()),
        output_path: written_path,
        success: true,
        duration_ms: started.elapsed().as_millis(),
        output_bytes: written_bytes.or(Some(meta.len())),
        stdout: format!("图像尺寸 {}x{}，色彩模式 {:?}", width, height, color),
        stderr: String::new(),
        preview_kind: Some("json".to_string()),
        preview_content: Some(pretty),
    }
}

fn resolve_external_binary(
    binary_id: &str,
    state: &RuntimesState,
    runtimes_dir: &Path,
) -> Option<PathBuf> {
    let candidate = PathBuf::from(binary_id);
    if is_executable(&candidate) {
        return Some(candidate);
    }
    if let Some(spec) = default_runtime_specs()
        .into_iter()
        .find(|s| s.id == binary_id)
    {
        if let Some(loc) = detect_runtime(&spec, state, runtimes_dir) {
            return Some(loc.path);
        }
    }
    if let Some(custom) = state.custom_runtime_paths.get(binary_id) {
        let p = PathBuf::from(custom);
        if is_executable(&p) {
            return Some(p);
        }
    }
    find_in_path(binary_id)
}

fn failed_item(
    input_path: Option<PathBuf>,
    output_path: Option<PathBuf>,
    started: Instant,
    message: &str,
) -> FileExecutionResult {
    FileExecutionResult {
        input_path,
        output_path,
        success: false,
        duration_ms: started.elapsed().as_millis(),
        output_bytes: None,
        stdout: String::new(),
        stderr: message.to_string(),
        preview_kind: None,
        preview_content: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_plugin::{PluginManifest, PluginRecord, PluginSource};
    use image::{Rgba, RgbaImage};
    use tempfile::tempdir;

    fn make_test_png(path: &Path) {
        let mut img = RgbaImage::from_pixel(64, 64, Rgba([255, 255, 255, 255]));
        for y in 16..48 {
            for x in 16..48 {
                img.put_pixel(x, y, Rgba([36, 92, 219, 255]));
            }
        }
        img.save(path).unwrap();
    }

    #[test]
    fn resolves_args_without_shell_injection_for_spaces_and_cjk() {
        let input = Path::new("/tmp/设计 稿件 $(whoami)/测试 图.png");
        let output = Path::new("/tmp/输出 目录/测试 图.svg");
        let mut cfg = Map::new();
        cfg.insert("color_mode".to_string(), Value::String("color".to_string()));
        cfg.insert("filter_speckle".to_string(), Value::from(4));

        let template = vec![
            "--input".to_string(),
            "{{input}}".to_string(),
            "--output".to_string(),
            "{{output}}".to_string(),
            "--colormode".to_string(),
            "{{config.color_mode}}".to_string(),
            "--speckle".to_string(),
            "{{config.filter_speckle}}".to_string(),
        ];

        let resolved = resolve_args(&template, Some(input), Some(output), output.parent(), &cfg);
        assert_eq!(resolved[1], "/tmp/设计 稿件 $(whoami)/测试 图.png");
        assert_eq!(resolved[3], "/tmp/输出 目录/测试 图.svg");
        assert_eq!(resolved[5], "color");
        assert_eq!(resolved[7], "4");
    }

    #[test]
    fn runs_builtin_vtracer_end_to_end_png_to_svg() {
        let tmp = tempdir().unwrap();
        let png_path = tmp.path().join("中文 测试图.png");
        make_test_png(&png_path);

        let manifest = PluginManifest::from_json_str(
            r#"{
              "schema_version": 1,
              "id": "vtracer-svg",
              "name": "位图转矢量 SVG",
              "version": "1.0.0",
              "description": "位图转 SVG",
              "author": "Creative Toolbox",
              "license": "MIT",
              "kind": "cli-tool",
              "category": "图像与矢量",
              "permissions": ["fs.read", "fs.write"],
              "accepted_extensions": ["png"],
              "action": {
                "type": "cli",
                "binary": "builtin:vtracer",
                "output_suffix": ".svg",
                "args_template": ["--input", "{{input}}", "--output", "{{output}}"]
              }
            }"#,
        )
        .unwrap();

        let record = PluginRecord {
            manifest,
            source: PluginSource::Builtin,
            root_dir: tmp.path().to_path_buf(),
            enabled: true,
            config: Map::new(),
        };

        let report = run_cli_plugin(
            &record,
            &[png_path],
            None,
            &RuntimesState::default(),
            tmp.path(),
        )
        .unwrap();

        assert_eq!(report.succeeded, 1);
        assert_eq!(report.failed, 0);
        let item = &report.items[0];
        let out_svg = item.output_path.as_ref().unwrap();
        assert!(out_svg.is_file());
        let svg_text = fs::read_to_string(out_svg).unwrap();
        assert!(svg_text.contains("<svg"));
    }

    #[test]
    fn runs_builtin_image_inspector_end_to_end() {
        let tmp = tempdir().unwrap();
        let png_path = tmp.path().join("sample.png");
        make_test_png(&png_path);

        let manifest = PluginManifest::from_json_str(
            r#"{
              "schema_version": 1,
              "id": "image-inspector",
              "name": "图像规格检查",
              "version": "1.0.0",
              "description": "检查图像信息",
              "author": "Creative Toolbox",
              "license": "MIT",
              "kind": "cli-tool",
              "category": "图像与矢量",
              "permissions": ["fs.read", "fs.write"],
              "accepted_extensions": ["png"],
              "action": {
                "type": "cli",
                "binary": "builtin:image-inspect",
                "args_template": ["--input", "{{input}}"]
              }
            }"#,
        )
        .unwrap();

        let record = PluginRecord {
            manifest,
            source: PluginSource::Builtin,
            root_dir: tmp.path().to_path_buf(),
            enabled: true,
            config: Map::new(),
        };

        let report = run_cli_plugin(
            &record,
            &[png_path],
            None,
            &RuntimesState::default(),
            tmp.path(),
        )
        .unwrap();

        assert_eq!(report.succeeded, 1);
        let preview = report.items[0].preview_content.as_ref().unwrap();
        assert!(preview.contains("\"width\": 64"));
        assert!(preview.contains("\"height\": 64"));
        assert!(preview.contains("\"sha256\""));
    }

    #[test]
    fn runs_builtin_image_convert_end_to_end() {
        let tmp = tempdir().unwrap();
        let png_path = tmp.path().join("poster.png");
        make_test_png(&png_path);

        let manifest = PluginManifest::from_json_str(
            r#"{
              "schema_version": 1,
              "id": "image-batch-convert",
              "name": "批量图片格式转换与缩放",
              "version": "1.0.0",
              "description": "批量转换图片格式与尺寸",
              "author": "Creative Toolbox",
              "license": "MIT",
              "kind": "cli-tool",
              "category": "图像与矢量",
              "permissions": ["fs.read", "fs.write"],
              "accepted_extensions": ["png", "jpg", "jpeg", "webp"],
              "action": {
                "type": "cli",
                "binary": "builtin:image-convert",
                "args_template": ["--input", "{{input}}", "--output", "{{output}}"],
                "output_suffix": ".converted.webp"
              }
            }"#,
        )
        .unwrap();

        let mut cfg = Map::new();
        cfg.insert("target_format".into(), Value::String("jpg".into()));
        cfg.insert("max_width".into(), Value::from(32));
        cfg.insert("jpeg_quality".into(), Value::from(88));

        let record = PluginRecord {
            manifest,
            source: PluginSource::Builtin,
            root_dir: tmp.path().to_path_buf(),
            enabled: true,
            config: cfg,
        };

        let report = run_cli_plugin(
            &record,
            &[png_path],
            None,
            &RuntimesState::default(),
            tmp.path(),
        )
        .unwrap();

        assert_eq!(report.succeeded, 1);
        assert_eq!(report.failed, 0);
        let out_file = report.items[0].output_path.as_ref().unwrap();
        assert!(out_file.is_file());
        assert!(out_file.to_string_lossy().ends_with(".converted.jpg"));
        let decoded = image::open(out_file).unwrap();
        assert_eq!(decoded.width(), 32);
        assert_eq!(decoded.height(), 32);
    }
}
