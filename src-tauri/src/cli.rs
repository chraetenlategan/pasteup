//! `pasteup next`, `pasteup mode cars`, ... controls the copy already running.
//!
//! Wayland has no global hotkeys, so this is how keys are bound there: point a
//! shortcut in the desktop's own keyboard settings at one of these commands.

use crate::{open_settings, Shared};
use tauri::{AppHandle, Manager};

const HELP: &str = "\
Pasteup: paste links, get a living desktop

  pasteup                     open the settings window
  pasteup --hidden            start in the tray
  pasteup next | previous     change the picture
  pasteup pause | resume      rest or continue
  pasteup favourite | hide    keep this picture, or never show it again
  pasteup mode <name>         switch mode (\"all\" for everything)
  pasteup add <link>... [--mode <name>]
  pasteup quit";

pub fn wants_help() -> bool {
    let help = std::env::args().nth(1).is_some_and(|a| matches!(a.as_str(), "help" | "--help" | "-h"));
    if help {
        println!("{HELP}");
    }
    help
}

/// Returns false when there was no command, so the window should open.
pub fn handle(app: &AppHandle, args: &[String]) -> bool {
    let engine = app.state::<Shared>().inner().clone();
    let find_mode = |name: &str| {
        let n = name.to_lowercase();
        let known = ["all", "favourites"].contains(&n.as_str()).then(|| n.clone());
        known.or_else(|| engine.config().modes.iter().find(|m| m.id == n || m.name.to_lowercase() == n).map(|m| m.id.clone()))
    };
    let rest = args.get(2..).unwrap_or_default();
    match args.get(1).map(String::as_str) {
        Some("next") => engine.next(None),
        Some("previous") => engine.previous(None),
        Some("favourite") => engine.favourite_here(),
        Some("hide") => engine.hide_here(),
        Some(p @ ("pause" | "resume")) => engine.set_paused(p == "pause"),
        Some("mode") => match rest.first().and_then(|n| find_mode(n)) {
            Some(id) => engine.set_mode(&id),
            None => log::warn!("no such mode: {rest:?}"),
        },
        Some("add") => {
            let split = rest.iter().position(|a| a == "--mode").unwrap_or(rest.len());
            let modes: Vec<String> = rest.get(split + 1..).unwrap_or_default().iter().filter_map(|n| find_mode(n)).collect();
            let links = rest[..split].join("\n");
            tauri::async_runtime::spawn(async move { log::info!("add: {}", engine.add_links(&links, modes).await) });
        }
        Some("quit") => app.exit(0),
        Some("open") => open_settings(app),
        _ => return false,
    }
    true
}
