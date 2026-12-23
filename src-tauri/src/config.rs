//! The saved configuration.
//!
//! `src/shared/defaults.json` is the single source of truth for every default:
//! whatever is on disk is merged over it, so old files keep working when new
//! settings appear. Purely visual settings (`style`) stay as raw JSON here
//! because only the wallpaper page interprets them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, fs, io, path::Path};

const DEFAULTS: &str = include_str!("../../src/shared/defaults.json");
const THEMES: &str = include_str!("../../src/shared/themes.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Image,
    Video,
    Youtube,
    Scene,
}

/// One thing that can hang on the wall.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    /// What the user pasted.
    pub src: String,
    /// Direct media URL, local path, YouTube id, or scene name.
    pub media: String,
    /// Tried when `media` cannot be fetched.
    #[serde(default)]
    pub fallback: Option<String>,
    #[serde(default)]
    pub thumb: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub credit: String,
    #[serde(default)]
    pub modes: Vec<String>,
    #[serde(default)]
    pub favourite: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default = "centre")]
    pub focus: [f32; 2],
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub feed: Option<String>,
    #[serde(default)]
    pub added: i64,
    #[serde(default)]
    pub error: Option<String>,
}

fn centre() -> [f32; 2] {
    [0.5, 0.5]
}

impl Item {
    pub fn is_portrait(&self) -> bool {
        self.kind == Kind::Image && self.width > 0 && self.height as f32 > self.width as f32 * 1.05
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mode {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub interval: Option<u64>,
    #[serde(default)]
    pub theme: Option<String>,
}

/// A board or collection that is checked again on a timer.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub id: String,
    pub url: String,
    pub name: String,
    #[serde(default)]
    pub modes: Vec<String>,
    #[serde(default = "six")]
    pub hours: u64,
    #[serde(default)]
    pub synced: i64,
    #[serde(default)]
    pub error: Option<String>,
    /// Media the user removed by hand; never brought back by a sync.
    #[serde(default)]
    pub dismissed: Vec<String>,
}

fn six() -> u64 {
    6
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorCfg {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub pinned: Option<String>,
    #[serde(default)]
    pub seconds: Option<u64>,
}

impl Default for MonitorCfg {
    fn default() -> Self {
        Self { enabled: true, mode: None, theme: None, pinned: None, seconds: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rotation {
    pub seconds: u64,
    pub order: String,
    pub change_on_start: bool,
    pub favourites_often: bool,
    pub change_on_unlock: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    /// 0 = Monday
    pub days: Vec<u8>,
    /// "HH:MM"; the rule holds until the next rule starts.
    pub start: String,
    pub mode: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Schedule {
    pub enabled: bool,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub note: String,
    pub style: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Performance {
    pub renderer: String,
    pub fps: u32,
    pub quality: f32,
    pub pause_when_covered: String,
    pub pause_on_battery: bool,
    pub pause_when_locked: bool,
    pub volume: f32,
    pub video_height: u32,
    pub cache_mb: u64,
    /// Minutes out of sight before the wallpaper pages are closed; 0 keeps them.
    pub release_after: u64,
    /// Program names that make every wallpaper rest while they run.
    pub rest_apps: Vec<String>,
}

/// Dims and warms every wallpaper between two times.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Night {
    pub on: bool,
    pub from: String,
    pub to: String,
    pub dim: f32,
    pub warmth: f32,
}

impl Night {
    pub fn active(&self, minute: u32) -> bool {
        match (self.on, parse_time(&self.from), parse_time(&self.to)) {
            (true, Some(a), Some(b)) if a <= b => (a..b).contains(&minute),
            (true, Some(a), Some(b)) => minute >= a || minute < b,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Desktop {
    pub taskbar_visibility: String,
    pub taskbar_opacity: u8,
    pub taskbar_align: String,
    pub taskbar_search: String,
    pub task_view: String,
    pub color_mode: String,
    pub hide_icons: bool,
    pub mirror_to_system: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hotkeys {
    pub enabled: bool,
    pub next: String,
    pub previous: String,
    pub pause: String,
    pub mode: String,
    pub favourite: String,
    pub hide: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPrefs {
    pub appearance: String,
    pub accent: String,
    pub autostart: bool,
    pub start_hidden: bool,
    pub welcomed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub version: u32,
    pub library: Vec<Item>,
    pub modes: Vec<Mode>,
    pub feeds: Vec<Feed>,
    pub active_mode: String,
    pub monitors: BTreeMap<String, MonitorCfg>,
    pub layout: String,
    pub rotation: Rotation,
    pub night: Night,
    pub schedule: Schedule,
    pub style: Value,
    pub themes: Vec<Theme>,
    pub performance: Performance,
    pub desktop: Desktop,
    pub hotkeys: Hotkeys,
    pub app: AppPrefs,
}

/// Objects merge key by key; anything else (arrays included) is replaced.
pub fn merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                merge(b.entry(k).or_insert(Value::Null), v);
            }
        }
        (b, o) => *b = o,
    }
}

pub fn builtin_themes() -> Vec<Theme> {
    serde_json::from_str(THEMES).expect("built-in themes are valid")
}

impl Default for Config {
    fn default() -> Self {
        Self::from_value(Value::Object(Map::new())).expect("built-in defaults are valid")
    }
}

impl Config {
    pub fn from_value(saved: Value) -> Result<Self, serde_json::Error> {
        let mut v: Value = serde_json::from_str(DEFAULTS)?;
        merge(&mut v, saved);
        let mut cfg: Config = serde_json::from_value(v)?;
        cfg.sanitise();
        Ok(cfg)
    }

    /// Loads the file. A damaged file is set aside rather than overwritten.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else { return Self::default() };
        match serde_json::from_str(&text).and_then(Self::from_value) {
            Ok(c) => c,
            Err(e) => {
                log::error!("settings file unreadable ({e}); starting fresh, old file kept as .broken");
                let _ = fs::copy(path, path.with_extension("broken.json"));
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }

    /// Applies a partial update coming from the settings window.
    pub fn patched(&self, patch: Value) -> Result<Self, String> {
        let mut v = serde_json::to_value(self).map_err(|e| e.to_string())?;
        let Value::Object(patch) = patch else { return Err("patch must be an object".into()) };
        for (k, p) in patch {
            // Maps the user can delete keys from are replaced whole.
            if k == "monitors" {
                v[&k] = p;
            } else {
                merge(&mut v[&k], p);
            }
        }
        Self::from_value(v).map_err(|e| e.to_string())
    }

    fn sanitise(&mut self) {
        self.rotation.seconds = self.rotation.seconds.clamp(5, 7 * 86_400);
        for m in &mut self.modes {
            m.interval = m.interval.map(|s| s.clamp(5, 7 * 86_400));
        }
        self.performance.fps = self.performance.fps.clamp(5, 144);
        self.performance.quality = self.performance.quality.clamp(0.25, 1.0);
        self.performance.volume = self.performance.volume.clamp(0.0, 1.0);
        self.performance.cache_mb = self.performance.cache_mb.clamp(100, 100_000);
        self.performance.release_after = self.performance.release_after.min(24 * 60);
        self.performance.rest_apps.retain(|a| !a.trim().is_empty());
        self.night.dim = self.night.dim.clamp(0.0, 0.9);
        self.night.warmth = self.night.warmth.clamp(0.0, 1.0);
        self.desktop.taskbar_opacity = self.desktop.taskbar_opacity.clamp(20, 100);
        for f in &mut self.feeds {
            f.hours = f.hours.clamp(1, 24 * 30);
        }
        let known = |id: &str| id == "all" || id == "favourites" || self.modes.iter().any(|m| m.id == id);
        if !known(&self.active_mode) {
            self.active_mode = "all".into();
        }
    }

    pub fn theme(&self, id: &str) -> Option<Theme> {
        self.themes.iter().find(|t| t.id == id).cloned().or_else(|| builtin_themes().into_iter().find(|t| t.id == id))
    }

    pub fn monitor(&self, key: &str) -> MonitorCfg {
        self.monitors.get(key).cloned().unwrap_or_default()
    }

    /// The mode a monitor shows right now.
    pub fn mode_for(&self, key: &str) -> String {
        match (self.layout.as_str(), self.monitor(key).mode) {
            ("independent", Some(m)) => m,
            _ => self.active_mode.clone(),
        }
    }

    /// Global style, then the mode's theme, then the monitor's own theme.
    pub fn style_for(&self, key: &str) -> Value {
        let mode = self.mode_for(key);
        let mut style = self.style.clone();
        let mode_theme = self.modes.iter().find(|m| m.id == mode).and_then(|m| m.theme.clone());
        for id in [mode_theme, self.monitor(key).theme].into_iter().flatten() {
            if let Some(t) = self.theme(&id) {
                merge(&mut style, t.style);
            }
        }
        style
    }

    pub fn seconds_for(&self, key: &str) -> u64 {
        let mode = self.mode_for(key);
        self.monitor(key)
            .seconds
            .filter(|_| self.layout == "independent")
            .or_else(|| self.modes.iter().find(|m| m.id == mode).and_then(|m| m.interval))
            .unwrap_or(self.rotation.seconds)
            .max(5)
    }

    /// Ids of everything that may be shown in `mode`, in library order.
    pub fn pool(&self, mode: &str) -> Vec<&Item> {
        self.library
            .iter()
            .filter(|i| !i.hidden && i.error.is_none())
            .filter(|i| match mode {
                "all" => true,
                "favourites" => i.favourite,
                m => i.modes.iter().any(|x| x == m),
            })
            .collect()
    }

    /// The mode the schedule asks for at this weekday (0 = Monday) and minute.
    pub fn scheduled_mode(&self, day: u8, minute: u32) -> Option<&str> {
        if !self.schedule.enabled {
            return None;
        }
        // Walk back up to a week to the most recent rule start.
        (0..8u8).find_map(|back| {
            let d = (day + 7 - back % 7) % 7;
            self.schedule
                .rules
                .iter()
                .filter(|r| r.days.contains(&d))
                .filter_map(|r| parse_time(&r.start).map(|t| (t, r)))
                .filter(|(t, _)| match back {
                    0 => *t <= minute,
                    7 => *t > minute,
                    _ => true,
                })
                .max_by_key(|(t, _)| *t)
                .map(|(_, r)| r.mode.as_str())
        })
    }
}

fn parse_time(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_and_themes_parse() {
        let c = Config::default();
        assert_eq!(c.active_mode, "all");
        assert!(builtin_themes().len() >= 6);
    }

    #[test]
    fn old_files_gain_new_settings() {
        let c = Config::from_value(json!({"rotation": {"seconds": 60}})).unwrap();
        assert_eq!(c.rotation.seconds, 60);
        assert_eq!(c.rotation.order, "shuffle");
    }

    #[test]
    fn unsafe_values_are_clamped() {
        let c = Config::from_value(json!({"rotation": {"seconds": 0}, "desktop": {"taskbarOpacity": 0}, "activeMode": "gone"})).unwrap();
        assert_eq!(c.rotation.seconds, 5);
        assert_eq!(c.desktop.taskbar_opacity, 20);
        assert_eq!(c.active_mode, "all");
    }

    #[test]
    fn theme_layers_over_style() {
        let c = Config::from_value(json!({"activeMode": "nature", "modes": [{"id": "nature", "name": "N", "theme": "bare"}]})).unwrap();
        let s = c.style_for("x");
        assert_eq!(s["clock"]["on"], false);
        assert_eq!(s["look"]["fit"], "smart");
    }

    #[test]
    fn schedule_carries_over_midnight_and_week() {
        let c = Config::from_value(json!({"schedule": {"enabled": true, "rules": [
            {"id": "a", "days": [0,1,2,3,4], "start": "08:00", "mode": "city"},
            {"id": "b", "days": [0,1,2,3,4], "start": "18:00", "mode": "space"}
        ]}})).unwrap();
        assert_eq!(c.scheduled_mode(0, 9 * 60), Some("city"));
        assert_eq!(c.scheduled_mode(1, 60), Some("space"));
        assert_eq!(c.scheduled_mode(6, 700), Some("space"));
        assert_eq!(c.scheduled_mode(0, 60), Some("space"));
    }

    #[test]
    fn single_weekly_rule_holds_all_week() {
        let c = Config::from_value(json!({"schedule": {"enabled": true, "rules": [{"id": "a", "days": [2], "start": "12:00", "mode": "city"}]}})).unwrap();
        assert_eq!(c.scheduled_mode(2, 60), Some("city"));
    }

    #[test]
    fn night_wraps_past_midnight() {
        let mut n = Config::default().night;
        assert!(!n.active(23 * 60), "off by default");
        n.on = true;
        assert!(n.active(23 * 60) && n.active(60) && !n.active(12 * 60) && !n.active(7 * 60));
        (n.from, n.to) = ("08:00".into(), "10:00".into());
        assert!(n.active(9 * 60) && !n.active(11 * 60) && !n.active(60));
    }

    #[test]
    fn patch_replaces_arrays_and_keeps_the_rest() {
        let c = Config::default().patched(json!({"style": {"effects": [{"kind": "snow"}]}})).unwrap();
        assert_eq!(c.style["effects"].as_array().unwrap().len(), 1);
        assert_eq!(c.style["clock"]["on"], true);
    }
}
