use super::{Caps, MonitorInfo};
use crate::config::Desktop;
use std::{
    collections::HashMap,
    fs,
    mem::size_of,
    path::{Path, PathBuf},
    sync::Mutex,
};
use windows::{
    core::{w, BOOL, HSTRING, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
            Gdi::MapWindowPoints,
        },
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED},
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD},
            StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS},
        },
        UI::{
            Shell::{DesktopWallpaper, IDesktopWallpaper, SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, DWPOS_FILL},
            WindowsAndMessaging::*,
        },
    },
};

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SEARCH: &str = r"Software\Microsoft\Windows\CurrentVersion\Search";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn prepare_environment() {}

pub fn caps() -> Caps {
    let modern = build_number() >= 22000;
    Caps {
        os: "windows",
        desktop: if modern { "Windows 11" } else { "Windows 10" }.into(),
        live: true,
        taskbar_visibility: vec!["show", "autohide", "hidden"],
        taskbar_opacity: true,
        taskbar_align: modern,
        taskbar_search: true,
        task_view: true,
        color_mode: true,
        hide_icons: true,
        cover_detection: true,
        note: String::new(),
    }
}

fn build_number() -> u32 {
    sysinfo::System::kernel_version().and_then(|v| v.split('.').next_back()?.parse().ok()).unwrap_or(0)
}

// ---------- behind the icons ----------

fn find(parent: Option<HWND>, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(parent, after, class, PCWSTR::null()).ok().filter(|h| !h.is_invalid()) }
}

/// The window to live in, and the icon layer to stay under when they share a parent.
fn host() -> Option<(HWND, Option<HWND>)> {
    let progman = find(None, None, w!("Progman"))?;
    unsafe {
        // Asks Explorer to split the desktop into a wallpaper and an icon layer.
        SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(0x1), SMTO_NORMAL, 1000, None);
    }
    // Windows 11 24H2 and later: icons and wallpaper are both children of Progman.
    let raised = unsafe { GetWindowLongPtrW(progman, GWL_EXSTYLE) } as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0;
    if raised {
        return Some((progman, find(Some(progman), None, w!("SHELLDLL_DefView"))));
    }
    // Earlier: a WorkerW sits right behind the one that holds the icons.
    let mut top = None;
    while let Some(w) = find(None, top, w!("WorkerW")) {
        if find(Some(w), None, w!("SHELLDLL_DefView")).is_some() {
            if let Some(worker) = find(None, Some(w), w!("WorkerW")) {
                return Some((worker, None));
            }
        }
        top = Some(w);
    }
    Some((progman, find(Some(progman), None, w!("SHELLDLL_DefView"))))
}

fn hwnd(win: &tauri::WebviewWindow) -> Option<HWND> {
    win.hwnd().ok().map(|h| HWND(h.0 as _))
}

pub fn attach(win: &tauri::WebviewWindow, m: &MonitorInfo) -> Result<(), String> {
    let me = hwnd(win).ok_or("window is gone")?;
    let (parent, icons) = host().ok_or("Explorer's desktop window was not found")?;
    unsafe {
        let style = GetWindowLongPtrW(me, GWL_STYLE) as u32;
        let style = style & !(WS_POPUP.0 | WS_OVERLAPPEDWINDOW.0) | WS_CHILD.0;
        SetWindowLongPtrW(me, GWL_STYLE, style as isize);
        let ex = GetWindowLongPtrW(me, GWL_EXSTYLE) as u32;
        let ex = ex & !(WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0) | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_LAYERED.0;
        SetWindowLongPtrW(me, GWL_EXSTYLE, ex as isize);
        let _ = SetLayeredWindowAttributes(me, COLORREF(0), 255, LWA_ALPHA);
        SetParent(me, Some(parent)).map_err(|e| e.to_string())?;
        let mut p = [POINT { x: m.x, y: m.y }];
        MapWindowPoints(None, Some(parent), &mut p);
        SetWindowPos(me, Some(icons.unwrap_or(HWND_BOTTOM)), p[0].x, p[0].y, m.width as i32, m.height as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED)
            .map_err(|e| e.to_string())
    }
}

/// False once Explorer restarted and took our parent window with it.
pub fn is_attached(win: &tauri::WebviewWindow) -> bool {
    hwnd(win).is_some_and(|h| unsafe { IsWindow(Some(h)).as_bool() && GetAncestor(h, GA_PARENT) != GetDesktopWindow() && !GetAncestor(h, GA_PARENT).is_invalid() })
}

// ---------- when to rest ----------

pub fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_ok() && s.ACLineStatus == 0 }
}

pub fn is_locked() -> bool {
    // The lock screen and UAC run on a desktop we are not allowed to open.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_ACCESS_FLAGS(0x0100)) {
            Ok(d) => {
                let _ = CloseDesktop(d);
                false
            }
            Err(_) => true,
        }
    }
}

pub fn cursor() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).ok()? };
    Some((p.x, p.y))
}

struct Sweep<'a> {
    monitors: &'a [MonitorInfo],
    maximized: bool,
    hit: Vec<String>,
}

/// Monitors whose wallpaper cannot be seen because a window fills them.
pub fn covered(monitors: &[MonitorInfo], rule: &str) -> Vec<String> {
    if rule == "never" {
        return vec![];
    }
    let mut s = Sweep { monitors, maximized: rule == "maximized", hit: vec![] };
    unsafe {
        let _ = EnumWindows(Some(sweep), LPARAM(&mut s as *mut _ as isize));
    }
    s.hit
}

unsafe extern "system" fn sweep(h: HWND, l: LPARAM) -> BOOL {
    let s = &mut *(l.0 as *mut Sweep);
    if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
        return true.into();
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
    let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    // Overlays such as screen recorders cover everything but are see-through.
    if cloaked != 0 || ex & (WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0) != 0 {
        return true.into();
    }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(h, &mut buf) as usize;
    let class = String::from_utf16_lossy(&buf[..n]);
    if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow") {
        return true.into();
    }
    let mut r = RECT::default();
    if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
        return true.into();
    }
    let zoomed = s.maximized && IsZoomed(h).as_bool();
    for m in s.monitors {
        let (mx, my) = (m.x + m.width as i32, m.y + m.height as i32);
        let fills = r.left <= m.x && r.top <= m.y && r.right >= mx && r.bottom >= my;
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let on = cx >= m.x && cx < mx && cy >= m.y && cy < my;
        if (fills || zoomed && on) && !s.hit.contains(&m.key) {
            s.hit.push(m.key.clone());
        }
    }
    true.into()
}

// ---------- ordinary wallpaper ----------

pub fn set_still(stills: &[(MonitorInfo, PathBuf)]) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let _ = dw.SetPosition(DWPOS_FILL);
        for i in 0..dw.GetMonitorDevicePathCount().map_err(|e| e.to_string())? {
            let Ok(id) = dw.GetMonitorDevicePathAt(i) else { continue };
            let Ok(r) = dw.GetMonitorRECT(PCWSTR(id.0)) else { continue };
            let hit = stills.iter().find(|(m, _)| m.x == r.left && m.y == r.top);
            if let Some((_, p)) = hit {
                dw.SetWallpaper(PCWSTR(id.0), &HSTRING::from(p.as_path())).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

// ---------- taskbar, colours, icons ----------

fn read_dword(key: &str, name: &str) -> Option<u32> {
    let (mut v, mut len) = (0u32, 4u32);
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut len))
            .is_ok()
            .then_some(v)
    }
}

fn write_dword(key: &str, name: &str, v: u32) -> Result<(), String> {
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_DWORD.0, Some(&v as *const _ as _), 4)
            .ok()
            .map_err(|e| e.to_string())
    }
}

fn broadcast(what: PCWSTR) {
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.0 as isize), SMTO_ABORTIFHUNG, 200, None);
    }
}

fn bars() -> Vec<HWND> {
    let mut v: Vec<HWND> = find(None, None, w!("Shell_TrayWnd")).into_iter().collect();
    let mut last = None;
    while let Some(h) = find(None, last, w!("Shell_SecondaryTrayWnd")) {
        v.push(h);
        last = Some(h);
    }
    v
}

fn bar_state(set: Option<u32>) -> u32 {
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bars().first().copied().unwrap_or_default(), ..Default::default() };
    unsafe {
        match set {
            Some(s) => {
                d.lParam = LPARAM(s as isize);
                SHAppBarMessage(ABM_SETSTATE, &mut d) as u32
            }
            None => SHAppBarMessage(ABM_GETSTATE, &mut d) as u32,
        }
    }
}

fn icons_list() -> Option<HWND> {
    let progman = find(None, None, w!("Progman"))?;
    let mut view = find(Some(progman), None, w!("SHELLDLL_DefView"));
    let mut top = None;
    while view.is_none() {
        let w = find(None, top, w!("WorkerW"))?;
        view = find(Some(w), None, w!("SHELLDLL_DefView"));
        top = Some(w);
    }
    find(view, None, w!("SysListView32"))
}

/// What each setting was before Pasteup touched it, kept on disk so a crash
/// cannot lose the user's own arrangement.
static BEFORE: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);

struct Keeper {
    file: PathBuf,
    map: HashMap<String, u32>,
    dirty: bool,
}

impl Keeper {
    fn open(dir: &Path) -> Self {
        let file = dir.join("before.json");
        let map = BEFORE.lock().unwrap().clone().unwrap_or_else(|| fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
        Self { file, map, dirty: false }
    }

    /// Wanted value if any, else the remembered original, else nothing to do.
    fn target(&mut self, name: &str, wanted: Option<u32>, now: u32) -> Option<u32> {
        match wanted {
            Some(v) => {
                if !self.map.contains_key(name) {
                    self.map.insert(name.into(), now);
                    self.dirty = true;
                }
                (v != now).then_some(v)
            }
            None => {
                let v = self.map.remove(name);
                self.dirty |= v.is_some();
                v.filter(|v| *v != now)
            }
        }
    }

    fn close(self) {
        if self.dirty {
            let _ = fs::write(&self.file, serde_json::to_vec(&self.map).unwrap_or_default());
        }
        *BEFORE.lock().unwrap() = Some(self.map);
    }
}

/// Applies the desktop section; anything set to "leave" goes back to how it was.
pub fn apply_desktop(d: &Desktop, data_dir: &Path) -> Vec<String> {
    let mut keep = Keeper::open(data_dir);
    let mut problems = vec![];
    let pick = |s: &str, opts: &[(&str, u32)]| opts.iter().find(|(n, _)| *n == s).map(|(_, v)| *v);

    // Snapshot first: later steps change what earlier reads would return.
    let hide = matches!(d.taskbar_visibility.as_str(), "autohide" | "hidden");
    let wanted = (d.taskbar_visibility != "leave").then_some(if hide { ABS_AUTOHIDE } else { 0 });
    if let Some(v) = keep.target("autohide", wanted, bar_state(None) & ABS_AUTOHIDE) {
        bar_state(Some(v));
    }
    let gone = d.taskbar_visibility == "hidden";
    let was_gone = keep.map.contains_key("hidden");
    if gone != was_gone {
        for b in bars() {
            unsafe {
                let _ = ShowWindow(b, if gone { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
        if gone { keep.map.insert("hidden".into(), 1); } else { keep.map.remove("hidden"); }
        keep.dirty = true;
    }

    let see_through = d.taskbar_opacity < 100;
    if see_through || keep.map.contains_key("opacity") {
        let layered = WS_EX_LAYERED.0 as isize;
        // 1 when the flag is ours to take away again.
        let ours = keep.map.get("opacity").copied().unwrap_or_else(|| {
            bars().first().is_none_or(|b| unsafe { GetWindowLongPtrW(*b, GWL_EXSTYLE) } & layered == 0) as _
        });
        for b in bars() {
            unsafe {
                let ex = GetWindowLongPtrW(b, GWL_EXSTYLE);
                SetWindowLongPtrW(b, GWL_EXSTYLE, ex | layered);
                let _ = SetLayeredWindowAttributes(b, COLORREF(0), (d.taskbar_opacity as u32 * 255 / 100) as u8, LWA_ALPHA);
                if !see_through && ours == 1 {
                    SetWindowLongPtrW(b, GWL_EXSTYLE, ex & !layered);
                }
            }
        }
        if see_through { keep.map.insert("opacity".into(), ours); } else { keep.map.remove("opacity"); }
        keep.dirty = true;
    }

    let mut shell = false;
    let mut colors = false;
    let rows = [
        (ADVANCED, "TaskbarAl", pick(&d.taskbar_align, &[("left", 0), ("center", 1)]), 1),
        (ADVANCED, "ShowTaskViewButton", pick(&d.task_view, &[("hide", 0), ("show", 1)]), 1),
        (SEARCH, "SearchboxTaskbarMode", pick(&d.taskbar_search, &[("hide", 0), ("icon", 1), ("box", 2)]), 1),
        (PERSONALIZE, "AppsUseLightTheme", pick(&d.color_mode, &[("dark", 0), ("light", 1)]), 1),
        (PERSONALIZE, "SystemUsesLightTheme", pick(&d.color_mode, &[("dark", 0), ("light", 1)]), 1),
    ];
    for (key, name, wanted, default) in rows {
        let now = read_dword(key, name).unwrap_or(default);
        if let Some(v) = keep.target(name, wanted, now) {
            match write_dword(key, name, v) {
                Ok(()) if key == PERSONALIZE => colors = true,
                Ok(()) => shell = true,
                Err(e) => problems.push(format!("{name}: {e}")),
            }
        }
    }
    if shell {
        broadcast(w!("TraySettings"));
    }
    if colors {
        broadcast(w!("ImmersiveColorSet"));
    }

    if d.hide_icons != keep.map.contains_key("icons") {
        if let Some(list) = icons_list() {
            unsafe {
                let _ = ShowWindow(list, if d.hide_icons { SW_HIDE } else { SW_SHOW });
            }
            if d.hide_icons { keep.map.insert("icons".into(), 1); } else { keep.map.remove("icons"); }
            keep.dirty = true;
        }
    }
    keep.close();
    problems
}

/// Settings that live in Explorer's windows vanish when Explorer restarts.
pub fn forget_window_state() {
    if let Some(m) = BEFORE.lock().unwrap().as_mut() {
        for k in ["hidden", "opacity", "icons"] {
            m.remove(k);
        }
    }
}
