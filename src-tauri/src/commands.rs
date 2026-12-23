//! What the settings window can ask for.

use crate::{config::Config, platform, tray, Shared};
use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct DataDir(pub PathBuf);

type Eng<'a> = State<'a, Shared>;

#[tauri::command]
pub async fn get_state(engine: Eng<'_>) -> Result<Value, String> {
    let mut s = engine.state();
    s["caps"] = json!(platform::caps_cached());
    s["base"] = json!(engine.base_url());
    s["version"] = json!(env!("CARGO_PKG_VERSION"));
    Ok(s)
}

/// Returns problems worth telling the user about.
#[tauri::command]
pub async fn patch_config(app: AppHandle, engine: Eng<'_>, patch: Value) -> Result<Vec<String>, String> {
    let before = engine.config();
    let after = before.patched(patch.clone())?;
    engine.edit(|c| {
        // Take only what was patched: a feed may have added items meanwhile.
        let fresh = c.patched(patch).unwrap_or_else(|_| after.clone());
        *c = fresh;
    });
    engine.settle();
    let mut problems = vec![];
    if before.desktop != after.desktop {
        problems.extend(apply_desktop(&app, &engine));
    }
    if before.hotkeys != after.hotkeys {
        problems.extend(bind_hotkeys(&app, &engine));
    }
    if before.app.autostart != after.app.autostart {
        let auto = app.autolaunch();
        if let Err(e) = if after.app.autostart { auto.enable() } else { auto.disable() } {
            problems.push(format!("Start at login could not be changed: {e}"));
        }
    }
    if before.modes != after.modes || before.active_mode != after.active_mode {
        tray::refresh(&app);
    }
    Ok(problems)
}

#[tauri::command]
pub async fn add_links(engine: Eng<'_>, text: String, modes: Vec<String>) -> Result<Value, String> {
    Ok(engine.add_links(&text, modes).await)
}

/// `patch` may carry: title, modes, favourite, hidden, focus.
#[tauri::command]
pub async fn update_items(engine: Eng<'_>, ids: Vec<String>, patch: Value) -> Result<(), String> {
    engine.edit(|c| {
        for i in c.library.iter_mut().filter(|i| ids.contains(&i.id)) {
            if let Some(v) = patch["title"].as_str() {
                i.title = v.into();
            }
            if let Some(v) = patch["favourite"].as_bool() {
                i.favourite = v;
            }
            if let Some(v) = patch["hidden"].as_bool() {
                i.hidden = v;
            }
            if let Ok(v) = serde_json::from_value(patch["modes"].clone()) {
                i.modes = v;
            }
            if let Ok(v) = serde_json::from_value(patch["focus"].clone()) {
                i.focus = v;
            }
        }
    });
    engine.settle();
    Ok(())
}

#[tauri::command]
pub async fn retry_items(engine: Eng<'_>, ids: Vec<String>) -> Result<(), String> {
    engine.edit(|c| c.library.iter_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.error = None));
    engine.settle();
    Ok(())
}

#[tauri::command]
pub async fn remove_items(engine: Eng<'_>, ids: Vec<String>) -> Result<(), String> {
    engine.remove(&ids);
    Ok(())
}

#[tauri::command]
pub async fn undo_removal(engine: Eng<'_>) -> Result<bool, String> {
    Ok(engine.undo_removal())
}

/// Names to choose from when picking programs the wallpaper should rest for.
#[tauri::command]
pub async fn running_programs() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(crate::programs).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_feed(engine: Eng<'_>, id: String, with_items: bool) -> Result<(), String> {
    engine.remove_feed(&id, with_items);
    Ok(())
}

#[tauri::command]
pub async fn sync_feeds(engine: Eng<'_>, id: String) -> Result<usize, String> {
    Ok(engine.sync_feeds(Some(id)).await)
}

#[tauri::command]
pub async fn step(engine: Eng<'_>, monitor: Option<String>, back: bool) -> Result<(), String> {
    if back { engine.previous(monitor.as_deref()) } else { engine.next(monitor.as_deref()) }
    Ok(())
}

#[tauri::command]
pub async fn show_item(engine: Eng<'_>, id: String, monitor: Option<String>) -> Result<(), String> {
    engine.show(&id, monitor.as_deref());
    Ok(())
}

#[tauri::command]
pub async fn set_paused(engine: Eng<'_>, paused: bool) -> Result<(), String> {
    engine.set_paused(paused);
    Ok(())
}

#[tauri::command]
pub async fn set_mode(engine: Eng<'_>, id: String) -> Result<(), String> {
    engine.set_mode(&id);
    Ok(())
}

/// The path comes from a save dialog the user just used.
#[tauri::command]
pub async fn export_file(path: PathBuf, contents: String) -> Result<(), String> {
    if path.extension().is_none_or(|e| e != "json") {
        return Err("Save it as a .json file.".into());
    }
    std::fs::write(path, contents).map_err(|e| format!("Could not save the file: {e}"))
}

#[tauri::command]
pub async fn import_file(app: AppHandle, engine: Eng<'_>, path: PathBuf) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not open the file: {e}"))?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "That file is not valid JSON.".to_string())?;
    if v["pasteup"] == "theme" && v["style"].is_object() {
        let mut t: crate::config::Theme = serde_json::from_value(v).map_err(|e| e.to_string())?;
        t.id = crate::engine::new_id();
        let name = t.name.clone();
        engine.edit(|c| c.themes.push(t));
        return Ok(format!("Added the theme “{name}”."));
    }
    if v["library"].is_array() && v["style"].is_object() {
        let c = Config::from_value(v).map_err(|e| format!("The backup could not be read: {e}"))?;
        engine.edit(|x| *x = c);
        engine.settle();
        bind_hotkeys(&app, &engine);
        apply_desktop(&app, &engine);
        return Ok("Restored the backup.".into());
    }
    Err("That file is neither a Pasteup theme nor a backup.".into())
}

#[tauri::command]
pub async fn cache_size(engine: Eng<'_>) -> Result<u64, String> {
    Ok(engine.cache.size())
}

#[tauri::command]
pub async fn clear_cache(engine: Eng<'_>) -> Result<u64, String> {
    engine.cache.clear();
    Ok(engine.cache.size())
}

pub fn apply_desktop(app: &AppHandle, engine: &Shared) -> Vec<String> {
    platform::apply_desktop(&engine.config().desktop, &app.state::<DataDir>().0)
}

/// Puts the taskbar, colours and icons back when Pasteup quits.
pub fn restore_desktop(app: &AppHandle) {
    let leave = Config::default().desktop;
    platform::apply_desktop(&leave, &app.state::<DataDir>().0);
}

pub fn bind_hotkeys(app: &AppHandle, engine: &Shared) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let h = engine.config().hotkeys.clone();
    if !h.enabled {
        engine.set_key_problems(vec![]);
        return vec![];
    }
    let mut problems = vec![];
    let actions: [(&str, &str, fn(&Shared)); 6] = [
        ("Next wallpaper", &h.next, |e| e.next(None)),
        ("Previous wallpaper", &h.previous, |e| e.previous(None)),
        ("Pause", &h.pause, |e| e.set_paused(!e.is_paused())),
        ("Switch mode", &h.mode, |e| e.cycle_mode()),
        ("Favourite", &h.favourite, |e| e.favourite_here()),
        ("Never show again", &h.hide, |e| e.hide_here()),
    ];
    for (name, keys, act) in actions {
        if keys.trim().is_empty() {
            continue;
        }
        let e = engine.clone();
        let r = gs.on_shortcut(keys, move |_, _, ev| {
            if ev.state == ShortcutState::Pressed {
                act(&e);
            }
        });
        if r.is_err() {
            problems.push(format!("{name}: {keys} is already used by another program."));
        }
    }
    engine.set_key_problems(problems.clone());
    problems
}
