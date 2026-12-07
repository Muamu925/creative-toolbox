use core_plugin::{
    effective_config, Permission, PluginActionSpec, PluginManifest, PluginRecord, PluginSource,
    PluginsState,
};
use core_runtime::{
    run_cli_plugin, run_cli_plugin_controlled, PluginRunReport, RunControl, RuntimeError,
    RuntimesState,
};
use image::{Rgba, RgbaImage};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
#[cfg(unix)]
use std::time::Duration;
use tempfile::tempdir;

const INSPECT: &str = include_str!("../../../plugins/image-inspector/ct-plugin.json");
const TRACE: &str = include_str!("../../../plugins/vtracer-svg/ct-plugin.json");

fn record(raw: &str, root: &Path) -> PluginRecord {
    let manifest = PluginManifest::from_json_str(raw).unwrap();
    let config = effective_config(&manifest, &PluginsState::default());
    PluginRecord {
        manifest,
        config,
        source: PluginSource::Builtin,
        root_dir: root.to_owned(),
        enabled: true,
    }
}
fn png(path: &Path) {
    RgbaImage::from_pixel(32, 32, Rgba([150, 40, 30, 255]))
        .save(path)
        .unwrap();
}
fn run(
    record: &PluginRecord,
    inputs: &[PathBuf],
    config: Value,
) -> Result<PluginRunReport, RuntimeError> {
    run_cli_plugin(
        record,
        inputs,
        config.as_object(),
        &RuntimesState::default(),
        &record.root_dir,
    )
}

#[test]
fn preview_requires_read_and_never_creates_output_directory() {
    let tmp = tempdir().unwrap();
    let image = tmp.path().join("image.png");
    png(&image);
    let mut plugin = record(INSPECT, tmp.path());
    plugin.manifest.permissions = vec![Permission::FsRead];
    let output = tmp.path().join("reports");
    let config = json!({"output_dir": output});
    assert_eq!(
        run(&plugin, std::slice::from_ref(&image), config.clone())
            .unwrap()
            .succeeded,
        1
    );
    assert!(matches!(
        run(
            &plugin,
            std::slice::from_ref(&image),
            json!({"write_json_report":true,"output_dir":output})
        ),
        Err(RuntimeError::PermissionDenied("fs.write"))
    ));
    plugin.manifest.permissions.clear();
    assert!(matches!(
        run(&plugin, &[image], config),
        Err(RuntimeError::PermissionDenied("fs.read"))
    ));
    assert!(!output.exists());
}

#[test]
fn disabled_plugins_and_invalid_configs_fail_before_io() {
    let tmp = tempdir().unwrap();
    let mut plugin = record(TRACE, tmp.path());
    plugin.enabled = false;
    assert!(matches!(
        run(&plugin, &[], json!({})),
        Err(RuntimeError::Disabled)
    ));
    plugin.enabled = true;
    for cfg in [
        json!({"filter_speckle": 33}),
        json!({"color_mode":"unknown"}),
        json!({"output_dir":"relative"}),
        json!({"color_precision":true}),
    ] {
        assert!(matches!(
            run(&plugin, &[], cfg),
            Err(RuntimeError::InvalidInput(_))
        ));
    }
}

#[test]
fn repeated_and_concurrent_outputs_preserve_existing_files() {
    let tmp = tempdir().unwrap();
    let input = tmp.path().join("draft.png");
    let existing = tmp.path().join("draft.inspect.json");
    fs::write(&existing, "previous report").unwrap();
    png(&input);
    let plugin = record(INSPECT, tmp.path());
    let mut paths = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let report = run(
                        &plugin,
                        std::slice::from_ref(&input),
                        json!({"write_json_report":true}),
                    )
                    .unwrap();
                    assert_eq!(report.succeeded, 1);
                    report.items[0].output_path.clone().unwrap()
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), 4);
    assert_eq!(fs::read(existing).unwrap(), b"previous report");
}

#[test]
fn fifty_images_update_progress_in_input_order() {
    let tmp = tempdir().unwrap();
    let input = tmp.path().join("image.png");
    png(&input);
    let plugin = record(TRACE, tmp.path());
    let inputs = (0..50)
        .map(|n| {
            let path = tmp.path().join(format!("sample-{n}.png"));
            fs::copy(&input, &path).unwrap();
            path
        })
        .collect::<Vec<_>>();
    let mut progress = Vec::new();
    let report = run_cli_plugin_controlled(
        &plugin,
        &inputs,
        None,
        &RuntimesState::default(),
        tmp.path(),
        &RunControl::default(),
        |n, total, item| {
            assert_eq!(total, 50);
            assert!(item.success);
            assert_eq!(item.input_path.as_ref(), Some(&inputs[n - 1]));
            progress.push(n);
        },
    )
    .unwrap();
    assert_eq!(report.succeeded, 50);
    assert_eq!(progress, (1..=50).collect::<Vec<_>>());
}

#[test]
fn cancellation_between_files_returns_published_results() {
    let tmp = tempdir().unwrap();
    let input = tmp.path().join("image.png");
    png(&input);
    let plugin = record(TRACE, tmp.path());
    let control = RunControl::default();
    let report = run_cli_plugin_controlled(
        &plugin,
        &[input.clone(), input],
        None,
        &RuntimesState::default(),
        tmp.path(),
        &control,
        |_, _, _| control.cancelled.store(true, Ordering::Relaxed),
    )
    .unwrap();
    assert!(report.cancelled);
    assert_eq!(report.total, 1);
    assert!(report.items[0].output_path.as_ref().unwrap().is_file());
}

#[test]
fn external_runner_checks_spawn_permission_before_engine_lookup() {
    let tmp = tempdir().unwrap();
    let mut plugin = record(INSPECT, tmp.path());
    let Some(PluginActionSpec::Cli(cli)) = &mut plugin.manifest.action else {
        unreachable!()
    };
    cli.binary = "test-engine".into();
    assert!(matches!(
        run(&plugin, &[], json!({})),
        Err(RuntimeError::PermissionDenied("process.spawn"))
    ));
}

#[cfg(unix)]
#[test]
fn external_copy_handles_literal_unicode_paths_and_nonzero_exit() {
    let tmp = tempdir().unwrap();
    let input = tmp.path().join("设计 {{config.preset}}.txt");
    fs::write(&input, "ok").unwrap();
    let mut plugin = record(TRACE, tmp.path());
    plugin.manifest.permissions.push(Permission::ProcessSpawn);
    let Some(PluginActionSpec::Cli(cli)) = &mut plugin.manifest.action else {
        unreachable!()
    };
    cli.binary = "/bin/cp".into();
    cli.args_template = vec!["{{input}}".into(), "{{output}}".into()];
    cli.output_suffix = Some(".copy.txt".into());
    let report = run(&plugin, std::slice::from_ref(&input), json!({})).unwrap();
    assert_eq!(report.succeeded, 1);
    assert_eq!(
        fs::read(report.items[0].output_path.as_ref().unwrap()).unwrap(),
        b"ok"
    );
    let Some(PluginActionSpec::Cli(cli)) = &mut plugin.manifest.action else {
        unreachable!()
    };
    cli.binary = "/usr/bin/false".into();
    let report = run(&plugin, &[input], json!({})).unwrap();
    assert_eq!(report.failed, 1);
    assert!(report.items[0].output_path.is_none());
}

#[test]
fn substitutions_preserve_literal_placeholder_text() {
    let config = Map::from_iter([("name".into(), json!("{{output}}"))]);
    let result = core_runtime::resolve_args(
        &["{{input}} {{config.name}}".into()],
        Some(Path::new("{{config.name}}")),
        None,
        None,
        &config,
    );
    assert_eq!(result, ["{{config.name}} {{output}}"]);
}

#[cfg(unix)]
#[test]
fn external_timeout_stops_a_running_process() {
    let tmp = tempdir().unwrap();
    let mut plugin = record(INSPECT, tmp.path());
    plugin.manifest.permissions = vec![Permission::ProcessSpawn];
    let Some(PluginActionSpec::Cli(cli)) = &mut plugin.manifest.action else {
        unreachable!()
    };
    cli.binary = "/bin/sleep".into();
    cli.input_mode = core_plugin::InputMode::None;
    cli.output_suffix = None;
    cli.args_template = vec!["10".into()];
    let control = RunControl {
        timeout: Duration::from_millis(100),
        ..RunControl::default()
    };
    let report = run_cli_plugin_controlled(
        &plugin,
        &[],
        None,
        &RuntimesState::default(),
        tmp.path(),
        &control,
        |_, _, _| {},
    )
    .unwrap();
    assert_eq!(report.failed, 1);
    assert!(report.items[0].stderr.contains("超时"));
    assert!(report.total_duration_ms < 5000);
}

#[test]
fn external_engine_runs_without_input_on_native_platform() {
    let tmp = tempdir().unwrap();
    let mut plugin = record(INSPECT, tmp.path());
    plugin.manifest.permissions = vec![Permission::ProcessSpawn];
    let Some(PluginActionSpec::Cli(cli)) = &mut plugin.manifest.action else {
        unreachable!()
    };
    cli.binary = std::env::current_exe().unwrap().display().to_string();
    cli.input_mode = core_plugin::InputMode::None;
    cli.output_suffix = None;
    cli.args_template = vec!["--list".into()];
    let report = run(&plugin, &[], json!({})).unwrap();
    assert_eq!(report.succeeded, 1);
    assert!(report.items[0]
        .stdout
        .contains("external_engine_runs_without_input_on_native_platform"));
}

#[test]
fn rejects_nonportable_output_suffixes_at_load_time() {
    let mut manifest: Value = serde_json::from_str(INSPECT).unwrap();
    for suffix in ["/report", "x\\report", ":stream", "trailing.", "trailing "] {
        manifest["action"]["output_suffix"] = json!(suffix);
        assert!(PluginManifest::from_json_str(&manifest.to_string()).is_err());
    }
}

#[test]
fn invalid_user_option_never_reaches_the_external_process() {
    let tmp = tempdir().unwrap();
    let mut plugin = record(INSPECT, tmp.path());
    plugin.manifest.permissions = vec![Permission::ProcessSpawn];
    let Some(PluginActionSpec::Cli(cli)) = &mut plugin.manifest.action else {
        unreachable!()
    };
    cli.binary = std::env::current_exe().unwrap().display().to_string();
    cli.input_mode = core_plugin::InputMode::None;
    cli.output_suffix = None;
    cli.args_template = vec!["{{config.label}}".into()];
    let report = run(&plugin, &[], json!({"label":"--list"})).unwrap();
    assert_eq!(report.failed, 1);
    assert!(report.items[0].stderr.contains("选项"));
}
