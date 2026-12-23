//! Everything that depends on the operating system.
//!
//! Each platform file provides the same functions; `caps` tells the settings
//! window which controls make sense on this desktop, so it never offers a
//! switch that would do nothing.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MonitorInfo {
    pub key: String,
    pub name: String,
    /// Physical pixels.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub primary: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Caps {
    pub os: &'static str,
    pub desktop: String,
    /// Animated wallpaper behind the icons is possible here.
    pub live: bool,
    pub taskbar_visibility: Vec<&'static str>,
    pub taskbar_opacity: bool,
    pub taskbar_align: bool,
    pub taskbar_search: bool,
    pub task_view: bool,
    pub color_mode: bool,
    pub hide_icons: bool,
    pub cover_detection: bool,
    pub note: String,
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::*;

/// Capabilities do not change while running, and asking can start processes.
pub fn caps_cached() -> &'static Caps {
    static CAPS: std::sync::OnceLock<Caps> = std::sync::OnceLock::new();
    CAPS.get_or_init(caps)
}
