mod commands;

use commands::AppContext;
use std::sync::Arc;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;

/// Minimal tray icon strictly for showing/hiding the main workbench and floating windows.
/// Intentionally keeps ZERO live status bar readouts and ZERO background polling threads.
fn setup_minimal_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let show_main = MenuItemBuilder::with_id("tray_show_main", "打开创作工具箱").build(app)?;
    let toggle_ai = MenuItemBuilder::with_id("tray_toggle_ai", "桌面 AI 助手悬浮窗").build(app)?;
    let toggle_hud = MenuItemBuilder::with_id("tray_toggle_hud", "桌面设备监测 HUD").build(app)?;
    let quit_item = MenuItemBuilder::with_id("tray_quit", "退出创作工具箱").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&show_main)
        .separator()
        .item(&toggle_ai)
        .item(&toggle_hud)
        .separator()
        .item(&quit_item)
        .build()?;

    let mut builder = TrayIconBuilder::with_id("ct-main-tray")
        .menu(&menu)
        .tooltip("创作工具箱 v2")
        .on_menu_event(move |app_handle, event| match event.id().as_ref() {
            "tray_show_main" => {
                if let Some(win) = app_handle.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
            "tray_toggle_ai" => {
                let _ = commands::toggle_floating_window_impl(
                    app_handle,
                    "assistant-float",
                    "创作工具箱 · 智能助手",
                    "index.html?window=assistant",
                    388.0,
                    560.0,
                );
            }
            "tray_toggle_hud" => {
                let _ = commands::toggle_floating_window_impl(
                    app_handle,
                    "telemetry-hud",
                    "创作工具箱 · 设备监测",
                    "index.html?window=hud",
                    326.0,
                    246.0,
                );
            }
            "tray_quit" => {
                app_handle.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    let _tray = builder.build(app)?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn spawn_windows_global_hotkeys(app_handle: tauri::AppHandle) {
    #[allow(dead_code)]
    #[repr(C)]
    struct WinMsg {
        hwnd: *mut core::ffi::c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(
            h_wnd: *mut core::ffi::c_void,
            id: i32,
            fs_modifiers: u32,
            vk: u32,
        ) -> i32;
        fn GetMessageW(
            lp_msg: *mut WinMsg,
            h_wnd: *mut core::ffi::c_void,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
        ) -> i32;
    }

    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_NOREPEAT: u32 = 0x4000;
    const WM_HOTKEY: u32 = 0x0312;
    const HOTKEY_AI: i32 = 1;
    const HOTKEY_HUD: i32 = 2;

    std::thread::spawn(move || {
        let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        let ok_ai = unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_AI, mods, 0x4A) } != 0; // Ctrl+Alt+J
        let ok_hud = unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_HUD, mods, 0x48) } != 0; // Ctrl+Alt+H
        if !ok_ai && !ok_hud {
            return;
        }
        let mut msg = WinMsg {
            hwnd: std::ptr::null_mut(),
            message: 0,
            w_param: 0,
            l_param: 0,
            time: 0,
            pt_x: 0,
            pt_y: 0,
        };
        while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
            if msg.message == WM_HOTKEY {
                match msg.w_param as i32 {
                    HOTKEY_AI => {
                        let _ = commands::toggle_floating_window_impl(
                            &app_handle,
                            "assistant-float",
                            "创作工具箱 · 智能助手",
                            "index.html?window=assistant",
                            388.0,
                            560.0,
                        );
                    }
                    HOTKEY_HUD => {
                        let _ = commands::toggle_floating_window_impl(
                            &app_handle,
                            "telemetry-hud",
                            "创作工具箱 · 设备监测",
                            "index.html?window=hud",
                            326.0,
                            246.0,
                        );
                    }
                    _ => {}
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let resources = commands::resource_root(&app.path().resource_dir()?)?;
            let ctx = Arc::new(AppContext::initialize(
                core_plugin::resolve_data_dir(),
                resources,
            )?);
            commands::ensure_idle_autosave_worker(Arc::clone(&ctx), Some(app.handle().clone()));
            app.manage(ctx);
            if let Err(err) = setup_minimal_tray(app) {
                eprintln!("初始化最小托盘图标失败（不影响主窗口）：{err}");
            }
            #[cfg(target_os = "windows")]
            spawn_windows_global_hotkeys(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_plugins,
            commands::rescan_plugins,
            commands::set_plugin_enabled,
            commands::save_plugin_config,
            commands::import_local_plugin,
            commands::install_marketplace_plugin,
            commands::run_plugin_action,
            commands::cancel_plugin_task,
            commands::list_external_tools,
            commands::launch_external_tool,
            commands::set_external_tool_path,
            commands::list_runtimes,
            commands::set_runtime_path,
            commands::get_marketplace_index,
            commands::get_app_paths,
            commands::open_path_in_os,
            commands::list_launch_profiles,
            commands::save_launch_profile,
            commands::delete_launch_profile,
            commands::discover_local_apps,
            commands::detect_linked_account_tools,
            commands::preflight_launch_profile,
            commands::execute_launch_profile,
            commands::probe_public_ip_timezone,
            commands::get_system_health,
            commands::get_desktop_shortcut_status,
            commands::create_desktop_shortcut,
            commands::remove_desktop_shortcut,
            commands::get_activity_dashboard,
            commands::sample_creative_activity,
            commands::record_rest_break,
            commands::save_rest_reminder_settings,
            commands::get_autosave_status,
            commands::save_autosave_guard_config,
            commands::mark_autosave_reopen_verified,
            commands::get_idle_autosave_state,
            commands::save_idle_autosave_config,
            commands::upsert_idle_autosave_rule,
            commands::delete_idle_autosave_rule,
            commands::clear_idle_autosave_events,
            commands::get_font_shelf,
            commands::add_font_folder,
            commands::remove_font_folder,
            commands::create_font_group,
            commands::update_font_metadata,
            commands::toggle_font_temp_activation,
            commands::export_font_glyph_index,
            commands::get_aip_bridge_status,
            commands::detect_illustrator_hosts,
            commands::install_aip_plugin,
            commands::get_assistant_config,
            commands::save_assistant_config,
            commands::search_assistant_docs,
            commands::ask_assistant,
            commands::ask_assistant_stream,
            commands::cancel_assistant_stream,
            commands::toggle_assistant_floating_window,
            commands::toggle_telemetry_hud_window,
            commands::set_current_window_always_on_top,
            commands::hide_current_window,
            commands::scan_storage_cleanup,
            commands::execute_storage_cleanup,
            commands::toggle_keep_awake,
            commands::get_keep_awake_status,
            commands::get_clipboard_toolkit,
            commands::capture_system_clipboard,
            commands::copy_clipboard_text,
            commands::toggle_clipboard_pin,
            commands::delete_clipboard_item,
            commands::clean_url_tracking,
            commands::save_text_snippet,
            commands::delete_text_snippet,
            commands::get_file_shelf,
            commands::add_file_shelf_items,
            commands::remove_file_shelf_item,
            commands::toggle_file_shelf_pin,
            commands::get_color_swatches,
            commands::pick_screen_color,
            commands::add_hex_color_swatch,
            commands::delete_color_swatch,
            commands::capture_screen_ocr,
            commands::recognize_image_ocr,
            commands::scan_app_leftovers,
            commands::trash_app_leftover_paths,
            commands::list_listening_ports_cmd,
            commands::stop_port_process_cmd,
            commands::check_brew_updates_cmd,
            commands::get_updater_state,
            commands::save_updater_config_cmd,
            commands::check_app_update,
            commands::skip_update_version,
            commands::download_app_update,
            commands::cancel_app_update_download,
            commands::apply_app_update_and_restart,
            commands::check_aip_sync_status,
        ])
        .run(tauri::generate_context!())
        .expect("启动创作工具箱 v2 时发生错误");
}
