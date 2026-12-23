mod cache;
mod cli;
mod commands;
mod config;
mod engine;
mod platform;
mod resolve;
mod server;
mod tray;
mod walls;

use engine::{Engine, Msg};
use serde_json::json;
use std::{sync::Arc, time::Duration};
use tauri::{async_runtime, AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// WebView2 requires every window of an app to agree on these.
/// - autoplay: a wallpaper never receives the click browsers wait for
/// - one renderer: monitors share a page process when WebView2 obliges (not always), about 30 MB less
/// - occlusion: windows under the desktop would otherwise be treated as hidden
#[cfg(windows)]
pub fn browser_args() -> String {
    let mut a = "--autoplay-policy=no-user-gesture-required --disable-features=CalculateNativeWinOcclusion,msWebOOUI,msPdfOOUI,msSmartScreenProtection --renderer-process-limit=1".to_string();
    // Lets tests look at the pages. Never compiled into a release.
    if let Some(port) = std::env::var_os("PASTEUP_DEBUG_PORT").filter(|_| cfg!(debug_assertions)) {
        a += &format!(" --remote-debugging-port={}", port.to_string_lossy());
    }
    a
}

pub type Shared = Arc<Engine>;

pub fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let app = app.clone();
    // Creating a web view on the main thread can deadlock on Windows.
    async_runtime::spawn(async move {
        let b = WebviewWindowBuilder::new(&app, "main", WebviewUrl::App("index.html".into()))
            .title("Pasteup")
            .inner_size(1180.0, 780.0)
            .min_inner_size(820.0, 560.0)
            .center();
        #[cfg(windows)]
        let b = b.additional_browser_args(&browser_args());
        if let Err(e) = b.build() {
            log::error!("could not open the settings window: {e}");
        }
    });
}

pub fn run() {
    if cli::wants_help() {
        return;
    }
    platform::prepare_environment();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,pasteup_lib=info")).init();

    // PASTEUP_HOME keeps everything in one folder: portable installs and tests.
    let home = std::env::var_os("PASTEUP_HOME").map(std::path::PathBuf::from);
    let data = home.clone().unwrap_or_else(|| dirs::config_dir().unwrap_or_default().join("pasteup"));
    let cache = home.map(|h| h.join("cache")).unwrap_or_else(|| dirs::cache_dir().unwrap_or_default().join("pasteup").join("media"));
    let engine = Engine::new(data.clone(), cache);
    let hidden = std::env::args().any(|a| a == "--hidden");

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !cli::handle(app, &args) {
                open_settings(app)
            }
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(engine.clone())
        .manage(commands::DataDir(data))
        .invoke_handler(tauri::generate_handler![
            commands::get_state, commands::patch_config, commands::add_links, commands::update_items, commands::remove_items,
            commands::remove_feed, commands::sync_feeds, commands::step, commands::show_item, commands::set_paused, commands::set_mode,
            commands::export_file, commands::import_file, commands::cache_size, commands::clear_cache, commands::retry_items,
            commands::undo_removal, commands::running_programs,
        ])
        .setup(move |app| {
            // Asks GTK questions that only the main thread may ask; everyone else reads the answer.
            platform::caps_cached();
            let h = app.handle().clone();
            let _ = engine.app.set(h.clone());
            async_runtime::block_on(server::start(engine.clone()))?;
            engine.set_monitors(walls::read_monitors(&h));
            if !engine.config().rotation.change_on_start {
                engine.settle();
            } else {
                engine.next(None);
            }
            tray::build(&h)?;
            commands::bind_hotkeys(&h, &engine);
            commands::apply_desktop(&h, &engine);
            async_runtime::spawn(heartbeat(h.clone(), engine.clone()));
            async_runtime::spawn(feeds(engine.clone()));
            async_runtime::spawn(cursor(engine.clone()));
            async_runtime::spawn(stats(engine.clone()));
            async_runtime::spawn(rest_apps(engine.clone()));
            let args: Vec<String> = std::env::args().collect();
            if !(cli::handle(&h, &args) || hidden || engine.config().app.start_hidden) {
                open_settings(&h);
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if w.label() == "main" && matches!(e, WindowEvent::Destroyed) {
                w.state::<Shared>().flush();
            }
        })
        .build(tauri::generate_context!())
        .expect("Pasteup could not start");

    app.run(|app, e| match e {
        // Closing the settings window keeps the wallpaper running.
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            app.state::<Shared>().flush();
            commands::restore_desktop(app);
        }
        _ => {}
    });
}

async fn heartbeat(app: AppHandle, engine: Shared) {
    let mut every = tokio::time::interval(Duration::from_secs(1));
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut walls = walls::Walls::default();
    let mut n = 0u64;
    loop {
        every.tick().await;
        if n % 3 == 0 && engine.set_monitors(walls::read_monitors(&app)) {
            engine.settle();
            engine.announce();
        }
        engine.tick();
        walls.sync(&app, &engine).await;
        if n % 600 == 30 {
            let e = engine.clone();
            let _ = async_runtime::spawn_blocking(move || e.cache.prune(e.config().performance.cache_mb * 1024 * 1024)).await;
        }
        n += 1;
    }
}

async fn feeds(engine: Shared) {
    tokio::time::sleep(Duration::from_secs(20)).await;
    loop {
        engine.sync_feeds(None).await;
        tokio::time::sleep(Duration::from_secs(300)).await;
    }
}

/// The desktop swallows mouse movement, so read it, but only while something reacts to it.
async fn cursor(engine: Shared) {
    let mut last = (0, 0);
    loop {
        let wanted = engine.monitors().iter().any(|m| {
            let s = engine.style_wants_cursor(&m.key);
            s && !engine.is_resting(&m.key)
        });
        if !wanted {
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        }
        for _ in 0..40 {
            if let Some(p) = platform::cursor().filter(|p| *p != last) {
                last = p;
                let _ = engine.tx.send(Msg::Cursor { x: p.0, y: p.1 });
            }
            tokio::time::sleep(Duration::from_millis(33)).await;
        }
    }
}

/// Names of running programs, sorted, without ".exe".
pub fn programs() -> Vec<String> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, sysinfo::ProcessRefreshKind::nothing());
    let set: std::collections::BTreeSet<String> = sys.processes().values().map(|p| bare(&p.name().to_string_lossy())).filter(|n| !n.is_empty()).collect();
    set.into_iter().collect()
}

fn bare(name: &str) -> String {
    let n = name.trim().to_lowercase();
    n.strip_suffix(".exe").map(String::from).unwrap_or(n)
}

/// Looks for the programs the user wants left alone, and only while there are any.
async fn rest_apps(engine: Shared) {
    loop {
        let want: Vec<String> = engine.config().performance.rest_apps.iter().map(|a| bare(a)).collect();
        let open = !want.is_empty() && async_runtime::spawn_blocking(programs).await.is_ok_and(|on| {
            // Linux cuts process names off after 15 characters.
            want.iter().any(|w| on.iter().any(|p| p == w || p.len() == 15 && w.starts_with(p.as_str())))
        });
        engine.set_rest_app_open(open);
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
}

async fn stats(engine: Shared) {
    let mut sys = sysinfo::System::new();
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let on = engine.monitors().iter().any(|m| engine.config().style_for(&m.key)["widgets"]["stats"]["on"] == true && !engine.is_resting(&m.key));
        if on {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let _ = engine.tx.send(Msg::Stats(json!({
                "cpu": sys.global_cpu_usage().round(),
                "memory": (sys.used_memory() as f64 / sys.total_memory().max(1) as f64 * 100.0).round(),
            })));
        }
    }
}
