mod color;
mod config;
mod crosshair;
mod wash;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use color::{ApplyReport, ColorSettings};
use config::{AppConfig, ColorPreset, CrosshairPreset, General};
use crosshair::{Crosshair, MonitorInfo};

/// True while the settings window has been torn down but the app is still
/// running in the tray. Nothing else may treat "no windows" as "time to quit".
static UI_PARKED: AtomicBool = AtomicBool::new(false);

struct GameTool {
    config: Mutex<AppConfig>,
    dir: PathBuf,
}

impl GameTool {
    fn persist(&self) {
        if let Ok(cfg) = self.config.lock() {
            cfg.save(&self.dir);
        }
    }
}

#[derive(Serialize)]
struct Caps {
    /// the compositor accepted a colour matrix, i.e. capture-visible colour works
    matrix: bool,
    version: String,
}

#[derive(Serialize)]
struct Snapshot {
    config: AppConfig,
    crosshair_enabled: bool,
    caps: Caps,
    monitors: Vec<MonitorInfo>,
}

fn caps() -> Caps {
    Caps {
        matrix: color::matrix_available(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

// ------------------------------------------------------------------ commands

#[tauri::command]
fn get_state(state: State<GameTool>) -> Snapshot {
    Snapshot {
        config: state.config.lock().unwrap().clone(),
        crosshair_enabled: crosshair::is_enabled(),
        caps: caps(),
        monitors: crosshair::monitors(),
    }
}

#[tauri::command]
fn apply_color(settings: ColorSettings, state: State<GameTool>) -> ApplyReport {
    let report = color::apply(&settings);
    state.config.lock().unwrap().color = settings;
    state.persist();
    report
}

#[tauri::command]
fn reset_color(state: State<GameTool>) -> ApplyReport {
    let defaults = ColorSettings::default();
    let report = color::apply(&defaults);
    state.config.lock().unwrap().color = defaults;
    state.persist();
    report
}

#[tauri::command]
fn set_crosshair(cfg: Crosshair, state: State<GameTool>) {
    crosshair::set_config(cfg);
    state.config.lock().unwrap().crosshair = cfg;
    state.persist();
}

#[tauri::command]
fn set_crosshair_enabled(enabled: bool, state: State<GameTool>) -> bool {
    // push the latest config first so enabling never flashes a stale crosshair
    crosshair::set_config(state.config.lock().unwrap().crosshair);
    crosshair::set_enabled(enabled);
    enabled
}

#[tauri::command]
fn list_monitors() -> Vec<MonitorInfo> {
    crosshair::monitors()
}

#[tauri::command]
fn save_crosshair_preset(name: String, state: State<GameTool>) -> Vec<CrosshairPreset> {
    let mut cfg = state.config.lock().unwrap();
    let current = cfg.crosshair;
    match cfg.crosshair_presets.iter_mut().find(|p| p.name == name) {
        Some(existing) => existing.crosshair = current,
        None => cfg.crosshair_presets.push(CrosshairPreset {
            name,
            crosshair: current,
        }),
    }
    let out = cfg.crosshair_presets.clone();
    drop(cfg);
    state.persist();
    out
}

#[tauri::command]
fn delete_crosshair_preset(name: String, state: State<GameTool>) -> Vec<CrosshairPreset> {
    let mut cfg = state.config.lock().unwrap();
    cfg.crosshair_presets.retain(|p| p.name != name);
    let out = cfg.crosshair_presets.clone();
    drop(cfg);
    state.persist();
    out
}

#[tauri::command]
fn save_color_preset(name: String, state: State<GameTool>) -> Vec<ColorPreset> {
    let mut cfg = state.config.lock().unwrap();
    let current = cfg.color;
    match cfg.color_presets.iter_mut().find(|p| p.name == name) {
        Some(existing) => existing.color = current,
        None => cfg.color_presets.push(ColorPreset {
            name,
            color: current,
        }),
    }
    let out = cfg.color_presets.clone();
    drop(cfg);
    state.persist();
    out
}

#[tauri::command]
fn delete_color_preset(name: String, state: State<GameTool>) -> Vec<ColorPreset> {
    let mut cfg = state.config.lock().unwrap();
    cfg.color_presets.retain(|p| p.name != name);
    let out = cfg.color_presets.clone();
    drop(cfg);
    state.persist();
    out
}

#[tauri::command]
fn export_crosshair(state: State<GameTool>) -> String {
    config::export_crosshair(&state.config.lock().unwrap().crosshair)
}

#[tauri::command]
fn import_crosshair(code: String, state: State<GameTool>) -> Result<Crosshair, String> {
    let parsed = config::import_crosshair(&code)?;
    crosshair::set_config(parsed);
    state.config.lock().unwrap().crosshair = parsed;
    state.persist();
    Ok(parsed)
}

#[tauri::command]
fn set_general(general: General, app: AppHandle, state: State<GameTool>) {
    state.config.lock().unwrap().general = general.clone();
    state.persist();
    register_hotkeys(&app, &general);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

// ------------------------------------------------------------------ hotkeys

fn register_hotkeys(app: &AppHandle, general: &General) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    for combo in [&general.hotkey_crosshair, &general.hotkey_color] {
        if combo.trim().is_empty() {
            continue;
        }
        if let Ok(shortcut) = combo.parse::<Shortcut>() {
            let _ = gs.register(shortcut);
        }
    }
}

/// Toggle whatever the pressed combo is bound to, then tell the UI so its
/// switches stay in sync with what the overlay is actually doing.
fn handle_hotkey(app: &AppHandle, pressed: &Shortcut) {
    let state = app.state::<GameTool>();
    let general = state.config.lock().unwrap().general.clone();
    let matches = |combo: &str| combo.parse::<Shortcut>().map(|s| s == *pressed).unwrap_or(false);

    if matches(&general.hotkey_crosshair) {
        let now = !crosshair::is_enabled();
        crosshair::set_config(state.config.lock().unwrap().crosshair);
        crosshair::set_enabled(now);
        let _ = app.emit("crosshair-toggled", now);
    } else if matches(&general.hotkey_color) {
        let mut cfg = state.config.lock().unwrap();
        cfg.color.enabled = !cfg.color.enabled;
        let settings = cfg.color;
        drop(cfg);
        color::apply(&settings);
        state.persist();
        let _ = app.emit("color-toggled", settings.enabled);
    }
}

// --------------------------------------------------------------------- tray

/// Bring the settings window back, rebuilding it if closing to tray tore it
/// down. Rebuilding costs about half a second and is why hiding can give the
/// WebView memory back instead of parking it.
fn show_ui(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("GameTool")
        .inner_size(960.0, 680.0)
        .min_inner_size(860.0, 580.0)
        .decorations(false)
        .resizable(true)
        .shadow(true)
        .center()
        .build();
    if built.is_ok() {
        UI_PARKED.store(false, Ordering::SeqCst);
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Open GameTool", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Toggle crosshair", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &toggle, &quit])?;

    let mut builder = TrayIconBuilder::with_id("gametool")
        .tooltip("GameTool")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_ui(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_ui(app),
            "toggle" => {
                let state = app.state::<GameTool>();
                let now = !crosshair::is_enabled();
                crosshair::set_config(state.config.lock().unwrap().crosshair);
                crosshair::set_enabled(now);
                let _ = app.emit("crosshair-toggled", now);
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

// --------------------------------------------------------------------- entry

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be registered first. A tray app is easy to launch twice by
        // accident, and two instances would fight over the same gamma ramp and
        // stack two overlays; instead the second launch just reopens the first.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_ui(app);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        handle_hotkey(app, shortcut);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            get_state,
            apply_color,
            reset_color,
            set_crosshair,
            set_crosshair_enabled,
            list_monitors,
            save_crosshair_preset,
            delete_crosshair_preset,
            save_color_preset,
            delete_color_preset,
            export_crosshair,
            import_crosshair,
            set_general,
            quit_app
        ])
        .setup(|app| {
            let dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let cfg = AppConfig::load(&dir);

            crosshair::set_config(cfg.crosshair);
            if cfg.general.apply_color_on_start && cfg.color.enabled {
                color::apply(&cfg.color);
            }
            if cfg.general.crosshair_on_start {
                crosshair::set_enabled(true);
            }
            register_hotkeys(app.handle(), &cfg.general);

            app.manage(GameTool {
                config: Mutex::new(cfg),
                dir,
            });
            build_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let to_tray = app
                    .state::<GameTool>()
                    .config
                    .lock()
                    .map(|c| c.general.minimize_to_tray)
                    .unwrap_or(false);
                if to_tray {
                    // Destroy rather than hide: a hidden WebView2 keeps its
                    // ~200 MB resident, which is exactly what you do not want
                    // sitting behind a game. Rust keeps the state, so the
                    // window rebuilds from scratch when you reopen it.
                    api.prevent_close();
                    UI_PARKED.store(true, Ordering::SeqCst);
                    let _ = window.destroy();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to start GameTool")
        .run(|app, event| match event {
            // Tearing the window down leaves zero windows, which Tauri would
            // normally read as "quit". While parked in the tray, it is not.
            tauri::RunEvent::ExitRequested { code, api, .. } => {
                if code.is_none() && UI_PARKED.load(Ordering::SeqCst) {
                    api.prevent_exit();
                }
            }
            tauri::RunEvent::Exit => {
                // Never leave someone's monitor tinted after we are gone.
                let reset = app
                    .state::<GameTool>()
                    .config
                    .lock()
                    .map(|c| c.general.reset_color_on_exit)
                    .unwrap_or(true);
                if reset {
                    color::reset();
                }
                wash::shutdown();
                crosshair::shutdown();
            }
            _ => {}
        });
}
