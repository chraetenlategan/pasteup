use crate::{open_settings, Shared};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id("tray")
        .icon(app.default_window_icon().cloned().expect("bundled icon"))
        .tooltip("Pasteup")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                open_settings(t.app_handle());
            }
        })
        .on_menu_event(|app, e| {
            let engine = app.state::<Shared>();
            match e.id().as_ref() {
                "open" => open_settings(app),
                "next" => engine.next(None),
                "previous" => engine.previous(None),
                "pause" => engine.set_paused(!engine.is_paused()),
                "favourite" => engine.favourite_here(),
                "hide" => engine.hide_here(),
                "quit" => app.exit(0),
                id => {
                    if let Some(m) = id.strip_prefix("mode:") {
                        engine.set_mode(m);
                    }
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let engine = app.state::<Shared>();
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let modes = Submenu::new(app, "Mode", true)?;
    let cfg = engine.config();
    let named = cfg.modes.iter().map(|m| (m.id.as_str(), m.name.as_str()));
    for (id, name) in [("all", "Everything"), ("favourites", "Favourites")].into_iter().chain(named) {
        modes.append(&CheckMenuItem::with_id(app, format!("mode:{id}"), name, true, cfg.active_mode == id, None::<&str>)?)?;
    }
    Menu::with_items(
        app,
        &[
            &item("open", "Open Pasteup")?,
            &PredefinedMenuItem::separator(app)?,
            &item("next", "Next wallpaper")?,
            &item("previous", "Previous wallpaper")?,
            &item("pause", if engine.is_paused() { "Resume" } else { "Pause" })?,
            &modes,
            &PredefinedMenuItem::separator(app)?,
            &item("favourite", "Favourite this picture, or undo")?,
            &item("hide", "Never show this picture again")?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", "Quit")?,
        ],
    )
}

/// Rebuilds the menu after modes were renamed or the pause state changed.
pub fn refresh(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let (Some(t), Ok(m)) = (a.tray_by_id("tray"), menu(&a)) {
            let _ = t.set_menu(Some(m));
        }
    });
}
