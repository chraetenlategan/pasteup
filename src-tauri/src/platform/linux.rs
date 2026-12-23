use super::{Caps, MonitorInfo};
use crate::config::Desktop;
use gtk::prelude::*;
use gtk_layer_shell::LayerShell;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
};
use x11rb::{
    connection::Connection,
    protocol::xproto::{AtomEnum, ConnectionExt, Window},
    rust_connection::RustConnection,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum De {
    Gnome,
    Kde,
    Xfce,
    Cinnamon,
    Mate,
    Other,
}

static DE: LazyLock<De> = LazyLock::new(|| {
    let d = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    match () {
        _ if d.contains("cinnamon") => De::Cinnamon,
        _ if d.contains("mate") => De::Mate,
        _ if d.contains("gnome") || d.contains("unity") => De::Gnome,
        _ if d.contains("kde") => De::Kde,
        _ if d.contains("xfce") => De::Xfce,
        _ => De::Other,
    }
});

fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var("GDK_BACKEND").as_deref() != Ok("x11")
}

/// Runs before GTK starts, while the environment may still be changed.
pub fn prepare_environment() {
    // GNOME has no layer-shell, but it does honour desktop windows from XWayland.
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && *DE == De::Gnome && std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
    // WebKit's DMABUF renderer draws blank windows on the NVIDIA driver.
    if Path::new("/proc/driver/nvidia").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

const DOCK: &str = "org.gnome.shell.extensions.dash-to-dock";
const XFCE_PANEL: [&str; 4] = ["-c", "xfce4-panel", "-p", "/panels/panel-1/autohide-behavior"];
const XFCE_ICONS: [&str; 4] = ["-c", "xfce4-desktop", "-p", "/desktop-icons/style"];

pub fn caps() -> Caps {
    let dock = *DE == De::Gnome && run("gsettings", &["list-keys", DOCK]).is_some();
    let layer = wayland() && gtk_layer_shell::is_supported();
    let live = !wayland() || layer;
    Caps {
        os: "linux",
        desktop: match *DE {
            De::Gnome => "GNOME",
            De::Kde => "KDE Plasma",
            De::Xfce => "Xfce",
            De::Cinnamon => "Cinnamon",
            De::Mate => "MATE",
            De::Other => "Linux",
        }
        .into(),
        live,
        taskbar_visibility: if dock || matches!(*DE, De::Kde | De::Xfce) { vec!["show", "autohide"] } else { vec![] },
        color_mode: matches!(*DE, De::Gnome | De::Kde | De::Cinnamon),
        hide_icons: *DE == De::Xfce,
        cover_detection: !wayland(),
        note: match () {
            _ if !live => "This Wayland desktop has no wallpaper layer, so pictures are set as ordinary wallpaper.".into(),
            _ if wayland() => "On Wayland, Pasteup cannot see other windows, so it does not rest when one covers the wallpaper.".into(),
            _ => String::new(),
        },
        ..Default::default()
    }
}

// ---------- behind the icons ----------

/// Must run on the GTK main thread.
pub fn attach(win: &tauri::WebviewWindow, m: &MonitorInfo) -> Result<(), String> {
    let old = win.gtk_window().map_err(|e| e.to_string())?;
    if wayland() {
        if !gtk_layer_shell::is_supported() {
            return Err("this desktop has no wallpaper layer".into());
        }
        // Layer-shell has to be set up before the window is realised, so move
        // the web view into a fresh one.
        let vbox = win.default_vbox().map_err(|e| e.to_string())?;
        old.remove(&vbox);
        let app = old.application().ok_or("no GTK application")?;
        let new = gtk::ApplicationWindow::new(&app);
        new.set_decorated(false);
        new.init_layer_shell();
        new.set_layer(gtk_layer_shell::Layer::Background);
        new.set_namespace("pasteup");
        new.set_exclusive_zone(-1);
        new.set_keyboard_mode(gtk_layer_shell::KeyboardMode::None);
        for e in [gtk_layer_shell::Edge::Top, gtk_layer_shell::Edge::Bottom, gtk_layer_shell::Edge::Left, gtk_layer_shell::Edge::Right] {
            new.set_anchor(e, true);
        }
        if let Some(d) = gdk::Display::default() {
            let (x, y) = ((m.x as f64 / m.scale) as i32 + 5, (m.y as f64 / m.scale) as i32 + 5);
            if let Some(mon) = d.monitor_at_point(x, y) {
                new.set_monitor(&mon);
            }
        }
        new.add(&vbox);
        // Closing the Tauri window must take the layer surface with it.
        let n = new.clone();
        old.connect_destroy(move |_| n.close());
        new.show_all();
        return Ok(());
    }
    old.set_type_hint(gdk::WindowTypeHint::Desktop);
    old.set_accept_focus(false);
    old.set_skip_taskbar_hint(true);
    old.set_skip_pager_hint(true);
    old.set_keep_below(true);
    old.stick();
    let s = m.scale.max(1.0);
    let (x, y, w, h) = ((m.x as f64 / s) as i32, (m.y as f64 / s) as i32, (m.width as f64 / s) as i32, (m.height as f64 / s) as i32);
    old.move_(x, y);
    old.resize(w, h);
    old.show_all();
    old.move_(x, y);
    Ok(())
}

pub fn is_attached(_: &tauri::WebviewWindow) -> bool {
    true
}

pub fn forget_window_state() {}

// ---------- when to rest ----------

pub fn on_battery() -> bool {
    let Ok(dir) = fs::read_dir("/sys/class/power_supply") else { return false };
    let read = |p: PathBuf| fs::read_to_string(p).unwrap_or_default().trim().to_string();
    dir.flatten().any(|e| {
        read(e.path().join("type")) == "Battery" && read(e.path().join("scope")) != "Device" && read(e.path().join("status")) == "Discharging"
    })
}

pub fn is_locked() -> bool {
    // Asked every second, so ask systemd only every fifth time.
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
    static N: AtomicU32 = AtomicU32::new(0);
    static LAST: AtomicBool = AtomicBool::new(false);
    if N.fetch_add(1, Relaxed) % 5 == 0 {
        let id = std::env::var("XDG_SESSION_ID").unwrap_or_else(|_| "auto".into());
        LAST.store(run("loginctl", &["show-session", &id, "-p", "LockedHint", "--value"]).as_deref() == Some("yes"), Relaxed);
    }
    LAST.load(Relaxed)
}

struct X {
    conn: RustConnection,
    root: Window,
    atoms: HashMap<&'static str, u32>,
}

static X11: LazyLock<Option<X>> = LazyLock::new(|| {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen].root;
    let mut atoms = HashMap::new();
    for n in [
        "_NET_CLIENT_LIST", "_NET_WM_STATE", "_NET_WM_STATE_FULLSCREEN", "_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WM_STATE_MAXIMIZED_HORZ",
        "_NET_WM_STATE_HIDDEN", "_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_DESKTOP", "_NET_WM_DESKTOP", "_NET_CURRENT_DESKTOP",
    ] {
        atoms.insert(n, conn.intern_atom(false, n.as_bytes()).ok()?.reply().ok()?.atom);
    }
    Some(X { conn, root, atoms })
});

impl X {
    fn prop(&self, w: Window, name: &str) -> Vec<u32> {
        self.conn
            .get_property(false, w, self.atoms[name], AtomEnum::ANY, 0, 4096)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }
}

pub fn cursor() -> Option<(i32, i32)> {
    if wayland() {
        return None;
    }
    let x = X11.as_ref()?;
    let r = x.conn.query_pointer(x.root).ok()?.reply().ok()?;
    Some((r.root_x as i32, r.root_y as i32))
}

pub fn covered(monitors: &[MonitorInfo], rule: &str) -> Vec<String> {
    if rule == "never" || wayland() {
        return vec![];
    }
    let Some(x) = X11.as_ref() else { return vec![] };
    let here = x.prop(x.root, "_NET_CURRENT_DESKTOP").first().copied();
    let mut hit = vec![];
    for w in x.prop(x.root, "_NET_CLIENT_LIST") {
        let state = x.prop(w, "_NET_WM_STATE");
        let has = |n: &str| state.contains(&x.atoms[n]);
        let big = has("_NET_WM_STATE_FULLSCREEN")
            || rule == "maximized" && has("_NET_WM_STATE_MAXIMIZED_VERT") && has("_NET_WM_STATE_MAXIMIZED_HORZ");
        if !big || has("_NET_WM_STATE_HIDDEN") || x.prop(w, "_NET_WM_WINDOW_TYPE").contains(&x.atoms["_NET_WM_WINDOW_TYPE_DESKTOP"]) {
            continue;
        }
        let desk = x.prop(w, "_NET_WM_DESKTOP").first().copied();
        if desk != here && desk != Some(u32::MAX) && here.is_some() {
            continue;
        }
        let Some(g) = x.conn.get_geometry(w).ok().and_then(|c| c.reply().ok()) else { continue };
        let Some(t) = x.conn.translate_coordinates(w, x.root, (g.width / 2) as i16, (g.height / 2) as i16).ok().and_then(|c| c.reply().ok()) else { continue };
        let (cx, cy) = (t.dst_x as i32, t.dst_y as i32);
        if let Some(m) = monitors.iter().find(|m| cx >= m.x && cx < m.x + m.width as i32 && cy >= m.y && cy < m.y + m.height as i32) {
            if !hit.contains(&m.key) {
                hit.push(m.key.clone());
            }
        }
    }
    hit
}

// ---------- ordinary wallpaper ----------

pub fn set_still(stills: &[(MonitorInfo, PathBuf)]) -> Result<(), String> {
    let Some((_, first)) = stills.iter().find(|(m, _)| m.primary).or(stills.first()) else { return Ok(()) };
    let p = first.to_string_lossy().to_string();
    let uri = format!("file://{p}");
    let ok = match *DE {
        De::Gnome => {
            run("gsettings", &["set", "org.gnome.desktop.background", "picture-uri-dark", &uri]);
            run("gsettings", &["set", "org.gnome.desktop.background", "picture-uri", &uri])
        }
        De::Cinnamon => run("gsettings", &["set", "org.cinnamon.desktop.background", "picture-uri", &uri]),
        De::Mate => run("gsettings", &["set", "org.mate.background", "picture-filename", &p]),
        De::Kde => run("plasma-apply-wallpaperimage", &[&p]),
        De::Xfce => {
            let props = run("xfconf-query", &["-c", "xfce4-desktop", "-l"]).unwrap_or_default();
            let mut any = None;
            for prop in props.lines().filter(|l| l.ends_with("/last-image")) {
                let mine = stills.iter().find(|(m, _)| prop.contains(&m.name)).map_or(p.clone(), |(_, f)| f.to_string_lossy().into());
                any = run("xfconf-query", &["-c", "xfce4-desktop", "-p", prop, "-s", &mine]).or(any);
            }
            any
        }
        De::Other if wayland() => {
            let mut any = None;
            for (m, f) in stills {
                let f = f.to_string_lossy();
                any = run("swww", &["img", "-o", &m.name, &f]).or_else(|| run("swaymsg", &["output", &m.name, "bg", &f, "fill"])).or(any);
            }
            any
        }
        De::Other => {
            let files: Vec<String> = stills.iter().map(|(_, f)| f.to_string_lossy().into()).collect();
            let mut args = vec!["--no-fehbg", "--bg-fill"];
            args.extend(files.iter().map(String::as_str));
            run("feh", &args)
        }
    };
    ok.map(|_| ()).ok_or_else(|| "No tool to set the wallpaper was found on this desktop.".into())
}

// ---------- panel, colours, icons ----------

fn remember(dir: &Path, name: &str, now: impl FnOnce() -> Option<String>, wanted: bool) -> Option<String> {
    let file = dir.join("before.json");
    let mut map: HashMap<String, String> = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let out = if wanted {
        if !map.contains_key(name) {
            map.insert(name.into(), now()?);
        }
        None
    } else {
        Some(map.remove(name)?)
    };
    let _ = fs::write(&file, serde_json::to_vec(&map).unwrap_or_default());
    out
}

fn plasma(script: &str) -> Option<String> {
    ["qdbus6", "qdbus", "qdbus-qt6"].iter().find_map(|q| run(q, &["org.kde.plasmashell", "/PlasmaShell", "org.kde.PlasmaShell.evaluateScript", script]))
}

/// Applies the desktop section; anything set to "leave" goes back to how it was.
pub fn apply_desktop(d: &Desktop, dir: &Path) -> Vec<String> {
    let mut problems = vec![];
    let vis = d.taskbar_visibility.as_str();
    let (touch, auto) = (vis != "leave", vis == "autohide");
    match *DE {
        De::Gnome if run("gsettings", &["list-keys", DOCK]).is_some() => {
            let old = remember(dir, "dock-fixed", || run("gsettings", &["get", DOCK, "dock-fixed"]), touch);
            let value = if touch { Some((!auto).to_string()) } else { old };
            if value.is_some_and(|v| run("gsettings", &["set", DOCK, "dock-fixed", &v]).is_none()) {
                problems.push("The dock did not accept the change.".into());
            }
        }
        De::Kde => {
            let old = remember(dir, "plasma-hiding", || plasma("print(panels()[0].hiding)"), touch);
            let value = if touch { Some(if auto { "autohide" } else { "none" }.to_string()) } else { old };
            if let Some(v) = value.filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric())) {
                if plasma(&format!("panels().forEach(p => p.hiding = '{v}')")).is_none() {
                    problems.push("Plasma did not accept the change.".into());
                }
            }
        }
        De::Xfce => {
            let old = remember(dir, "xfce-autohide", || run("xfconf-query", &XFCE_PANEL).or(Some("0".into())), touch);
            if let Some(v) = if touch { Some(if auto { "2" } else { "0" }.to_string()) } else { old } {
                run("xfconf-query", &[&XFCE_PANEL[..], &["-n", "-t", "uint", "-s", &v]].concat());
            }
            let old = remember(dir, "xfce-icons", || run("xfconf-query", &XFCE_ICONS).or(Some("2".into())), d.hide_icons);
            if let Some(v) = if d.hide_icons { Some("0".to_string()) } else { old } {
                run("xfconf-query", &[&XFCE_ICONS[..], &["-n", "-t", "int", "-s", &v]].concat());
            }
        }
        _ => {}
    }

    let touch = d.color_mode != "leave";
    let dark = d.color_mode == "dark";
    match *DE {
        De::Gnome => {
            let get = || run("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]).map(|s| s.trim_matches('\'').to_string());
            let old = remember(dir, "color-scheme", get, touch);
            if let Some(v) = if touch { Some(if dark { "prefer-dark" } else { "default" }.to_string()) } else { old } {
                run("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", &v]);
            }
        }
        De::Cinnamon => {
            let get = || run("gsettings", &["get", "org.x.apps.portal", "color-scheme"]).map(|s| s.trim_matches('\'').to_string());
            let old = remember(dir, "color-scheme", get, touch);
            if let Some(v) = if touch { Some(if dark { "prefer-dark" } else { "prefer-light" }.to_string()) } else { old } {
                run("gsettings", &["set", "org.x.apps.portal", "color-scheme", &v]);
            }
        }
        De::Kde => {
            let get = || run("kreadconfig6", &["--group", "General", "--key", "ColorScheme"]);
            let old = remember(dir, "color-scheme", get, touch);
            if let Some(v) = if touch { Some(if dark { "BreezeDark" } else { "BreezeLight" }.to_string()) } else { old } {
                run("plasma-apply-colorscheme", &[&v]);
            }
        }
        _ => {}
    }
    problems
}
