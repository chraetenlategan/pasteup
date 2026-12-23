//! Decides what hangs on each monitor and when it changes.

use crate::{
    cache::{self, Cache},
    config::{Config, Feed, Item, Kind},
    platform::{self, MonitorInfo},
    resolve::{self, Found},
};
use chrono::{Datelike, Local, Timelike};
use rand::seq::{IndexedRandom, SliceRandom};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, OnceLock, RwLock},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

/// All monitors share this slot unless the layout is "independent".
const SHARED: &str = "*";
const HISTORY: usize = 50;

#[derive(Clone, Debug)]
pub enum Msg {
    /// Something a wallpaper page shows has changed.
    Scene,
    Stats(Value),
    Cursor { x: i32, y: i32 },
}

#[derive(Default)]
struct Slot {
    current: Option<String>,
    /// Extra portrait pictures to hang beside a portrait one.
    beside: Vec<String>,
    history: Vec<String>,
    bag: Vec<String>,
    upcoming: Option<String>,
    due: Option<Instant>,
    mode: String,
}

#[derive(Default)]
struct Runtime {
    monitors: Vec<MonitorInfo>,
    slots: BTreeMap<String, Slot>,
    paused: BTreeMap<String, String>,
    user_paused: bool,
    /// Since when each wallpaper has been out of sight.
    unseen: BTreeMap<String, Instant>,
    locked: bool,
    night: bool,
    scheduled: Option<String>,
    failures: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MonitorState {
    #[serde(flatten)]
    info: MonitorInfo,
    current: Option<String>,
    paused: Option<String>,
    seconds_left: Option<u64>,
}

pub struct Engine {
    pub app: OnceLock<AppHandle>,
    pub http: reqwest::Client,
    pub cache: Cache,
    pub token: String,
    pub port: OnceLock<u16>,
    pub tx: broadcast::Sender<Msg>,
    config_path: PathBuf,
    /// Shared rather than copied: this is read several times a second, and a library can be large.
    cfg: RwLock<Arc<Config>>,
    rt: Mutex<Runtime>,
    dirty: Mutex<bool>,
    /// The library as it was before the last removal.
    undo: Mutex<Option<Arc<Config>>>,
    /// Wallpaper pages listening for changes, by monitor.
    viewers: Mutex<BTreeMap<String, u32>>,
    rest_app_open: AtomicBool,
    /// Hotkeys another program already holds, in words for the settings window.
    key_problems: Mutex<Vec<String>>,
}

/// Counts one listening wallpaper page for as long as it lives.
pub struct Viewer(Arc<Engine>, String);

impl Viewer {
    pub fn new(e: &Arc<Engine>, key: &str) -> Self {
        *e.viewers.lock().unwrap().entry(key.into()).or_default() += 1;
        Self(e.clone(), key.into())
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        if let Some(n) = self.0.viewers.lock().unwrap().get_mut(&self.1) {
            *n = n.saturating_sub(1);
        }
    }
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn new_id() -> String {
    format!("{:012x}", rand::random::<u64>() >> 16)
}

impl Engine {
    pub fn new(config_dir: PathBuf, cache_dir: PathBuf) -> Arc<Self> {
        let _ = std::fs::create_dir_all(&config_dir);
        let config_path = config_dir.join("pasteup.json");
        let http = resolve::client();
        Arc::new(Self {
            app: OnceLock::new(),
            cache: Cache::new(cache_dir, http.clone()),
            http,
            token: format!("{:032x}", rand::random::<u128>()),
            port: OnceLock::new(),
            tx: broadcast::channel(64).0,
            cfg: RwLock::new(Arc::new(Config::load(&config_path))),
            config_path,
            rt: Mutex::default(),
            dirty: Mutex::new(false),
            undo: Mutex::default(),
            viewers: Mutex::default(),
            rest_app_open: AtomicBool::new(false),
            key_problems: Mutex::default(),
        })
    }

    pub fn config(&self) -> Arc<Config> {
        self.cfg.read().unwrap().clone()
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/{}", self.port.get().copied().unwrap_or(0), self.token)
    }

    /// Changes the configuration, then tells every window.
    pub fn edit<R>(&self, f: impl FnOnce(&mut Config) -> R) -> R {
        let r = f(Arc::make_mut(&mut self.cfg.write().unwrap()));
        *self.dirty.lock().unwrap() = true;
        self.announce();
        r
    }

    pub fn announce(&self) {
        let _ = self.tx.send(Msg::Scene);
        if let Some(app) = self.app.get() {
            let _ = app.emit("state", self.state());
        }
    }

    /// Writes to disk at most once a second, and on exit.
    pub fn flush(&self) {
        if std::mem::take(&mut *self.dirty.lock().unwrap()) {
            if let Err(e) = self.config().save(&self.config_path) {
                log::error!("could not save settings: {e}");
            }
        }
    }

    pub fn state(&self) -> Value {
        json!({ "config": &*self.config(), "runtime": self.runtime() })
    }

    pub fn runtime(&self) -> Value {
        let layout = self.cfg.read().unwrap().layout.clone();
        let rt = self.rt.lock().unwrap();
        let monitors: Vec<MonitorState> = rt
            .monitors
            .iter()
            .map(|m| {
                let slot = rt.slots.get(slot_key(&layout, &m.key));
                MonitorState {
                    info: m.clone(),
                    current: slot.and_then(|s| s.current.clone()),
                    paused: rt.paused.get(&m.key).cloned(),
                    seconds_left: slot.and_then(|s| s.due).map(|d| d.saturating_duration_since(Instant::now()).as_secs()),
                }
            })
            .collect();
        json!({ "monitors": monitors, "paused": rt.user_paused, "keyProblems": *self.key_problems.lock().unwrap() })
    }

    pub fn monitors(&self) -> Vec<MonitorInfo> {
        self.rt.lock().unwrap().monitors.clone()
    }

    /// Returns true when the set or arrangement of monitors changed.
    pub fn set_monitors(&self, list: Vec<MonitorInfo>) -> bool {
        let mut rt = self.rt.lock().unwrap();
        if rt.monitors == list {
            return false;
        }
        rt.monitors = list;
        true
    }

    // ---------- choosing ----------

    fn advance(&self, rt: &mut Runtime, cfg: &Config, key: &str) {
        let mode = cfg.mode_for(key);
        let slot = rt.slots.entry(slot_key(&cfg.layout, key).to_string()).or_default();
        let pick = slot.upcoming.take().filter(|_| slot.mode == mode).filter(|id| cfg.pool(&mode).iter().any(|i| &i.id == id));
        let pick = pick.or_else(|| draw(cfg, slot, &mode));
        slot.mode = mode;
        self.hang(cfg, slot, key, pick, true);
    }

    fn hang(&self, cfg: &Config, slot: &mut Slot, key: &str, pick: Option<String>, remember: bool) {
        if remember {
            if let Some(old) = slot.current.take().filter(|o| Some(o) != pick.as_ref()) {
                slot.history.push(old);
                if slot.history.len() > HISTORY {
                    slot.history.remove(0);
                }
            }
        }
        let main = pick.as_ref().and_then(|id| cfg.library.iter().find(|i| &i.id == id));
        slot.beside = match main {
            Some(m) if m.is_portrait() => {
                let pool = cfg.pool(&slot.mode);
                let mates: Vec<&&Item> = pool.iter().filter(|i| i.id != m.id && i.is_portrait()).collect();
                mates.choose_multiple(&mut rand::rng(), 4).map(|i| i.id.clone()).collect()
            }
            _ => vec![],
        };
        slot.current = pick;
        slot.due = Some(Instant::now() + Duration::from_secs(cfg.seconds_for(key)));
        slot.upcoming = draw(cfg, slot, &slot.mode.clone());
    }

    /// Runs `f` for one monitor, or once per slot when `key` is None.
    fn for_slots(&self, key: Option<&str>, mut f: impl FnMut(&mut Runtime, &Config, &str)) {
        let cfg = self.config();
        let mut rt = self.rt.lock().unwrap();
        let mut seen = HashSet::new();
        for m in rt.monitors.clone() {
            if key.is_none_or(|k| k == m.key) && seen.insert(slot_key(&cfg.layout, &m.key).to_string()) {
                f(&mut rt, &cfg, &m.key);
            }
        }
        drop(rt);
        self.announce();
    }

    pub fn next(&self, key: Option<&str>) {
        self.for_slots(key, |rt, cfg, k| self.advance(rt, cfg, k));
    }

    pub fn previous(&self, key: Option<&str>) {
        self.for_slots(key, |rt, cfg, k| {
            let slot = rt.slots.entry(slot_key(&cfg.layout, k).to_string()).or_default();
            while let Some(id) = slot.history.pop() {
                if cfg.library.iter().any(|i| i.id == id && !i.hidden) {
                    self.hang(cfg, slot, k, Some(id), false);
                    break;
                }
            }
        });
    }

    pub fn show(&self, id: &str, key: Option<&str>) {
        self.for_slots(key, |rt, cfg, k| {
            let mode = cfg.mode_for(k);
            let slot = rt.slots.entry(slot_key(&cfg.layout, k).to_string()).or_default();
            slot.mode = mode;
            self.hang(cfg, slot, k, Some(id.to_string()), true);
        });
    }

    pub fn set_paused(&self, on: bool) {
        self.rt.lock().unwrap().user_paused = on;
        self.refresh_pauses();
        self.announce();
        self.refresh_tray();
    }

    fn refresh_tray(&self) {
        if let Some(app) = self.app.get() {
            crate::tray::refresh(app);
        }
    }

    // ---------- the picture in front of the user ----------

    /// The monitor the mouse is on, which is what "this picture" means for a hotkey.
    pub fn here(&self) -> Option<String> {
        let mons = self.monitors();
        let under = platform::cursor().and_then(|(x, y)| {
            mons.iter().find(|m| (m.x..m.x + m.width as i32).contains(&x) && (m.y..m.y + m.height as i32).contains(&y))
        });
        under.or_else(|| mons.iter().find(|m| m.primary)).or(mons.first()).map(|m| m.key.clone())
    }

    pub fn current(&self, key: &str) -> Option<Item> {
        let cfg = self.config();
        let pinned = cfg.monitor(key).pinned.filter(|_| cfg.layout == "independent");
        let id = pinned.or_else(|| self.rt.lock().unwrap().slots.get(slot_key(&cfg.layout, key))?.current.clone())?;
        self.item(&id)
    }

    pub fn favourite_here(&self) {
        let Some(item) = self.here().and_then(|k| self.current(&k)) else { return };
        self.edit(|c| c.library.iter_mut().filter(|i| i.id == item.id).for_each(|i| i.favourite = !item.favourite));
    }

    pub fn hide_here(&self) {
        let Some(item) = self.here().and_then(|k| self.current(&k)) else { return };
        self.edit(|c| {
            c.library.iter_mut().filter(|i| i.id == item.id).for_each(|i| i.hidden = true);
            unpin(c, &[item.id.clone()]);
        });
        self.settle();
    }

    // ---------- watching the wallpaper pages ----------

    pub fn viewers(&self, key: &str) -> u32 {
        self.viewers.lock().unwrap().get(key).copied().unwrap_or(0)
    }

    /// Nobody has been able to see this wallpaper for a while.
    pub fn long_unseen(&self, key: &str, minutes: u64) -> bool {
        minutes > 0 && self.rt.lock().unwrap().unseen.get(key).is_some_and(|t| t.elapsed() >= Duration::from_secs(minutes * 60))
    }

    pub fn set_key_problems(&self, list: Vec<String>) {
        *self.key_problems.lock().unwrap() = list;
        self.announce();
    }

    pub fn set_rest_app_open(&self, on: bool) {
        self.rest_app_open.store(on, Ordering::Relaxed);
    }

    pub fn is_resting(&self, key: &str) -> bool {
        self.rt.lock().unwrap().paused.contains_key(key)
    }

    pub fn style_wants_cursor(&self, key: &str) -> bool {
        let s = self.config().style_for(key);
        s["look"]["motion"] == "parallax" || s["effects"].as_array().is_some_and(|a| a.iter().any(|e| e["kind"] == "ripples"))
    }

    pub fn is_paused(&self) -> bool {
        self.rt.lock().unwrap().user_paused
    }

    pub fn set_mode(&self, id: &str) {
        self.edit(|c| c.active_mode = id.to_string());
        self.settle();
        self.refresh_tray();
    }

    pub fn cycle_mode(&self) {
        let c = self.config();
        let mut ids = vec!["all".to_string()];
        ids.extend(c.modes.iter().filter(|m| !c.pool(&m.id).is_empty()).map(|m| m.id.clone()));
        let at = ids.iter().position(|i| *i == c.active_mode).unwrap_or(0);
        self.set_mode(&ids[(at + 1) % ids.len()]);
    }

    /// Brings every slot in line with the configuration: right mode, a picture
    /// that still exists, and a timer no longer than the chosen interval.
    pub fn settle(&self) {
        let cfg = self.config();
        let mut changed = false;
        {
            let mut rt = self.rt.lock().unwrap();
            for m in rt.monitors.clone() {
                let sk = slot_key(&cfg.layout, &m.key).to_string();
                let mode = cfg.mode_for(&m.key);
                let secs = Duration::from_secs(cfg.seconds_for(&m.key));
                let slot = rt.slots.entry(sk).or_default();
                let alive = slot.current.as_ref().is_some_and(|c| cfg.library.iter().any(|i| &i.id == c && !i.hidden && i.error.is_none()));
                if slot.mode != mode || (!alive && (slot.current.is_some() || !cfg.pool(&mode).is_empty())) {
                    self.advance(&mut rt, &cfg, &m.key);
                    changed = true;
                } else if slot.due.is_none_or(|d| d > Instant::now() + secs) {
                    slot.due = Some(Instant::now() + secs);
                }
            }
        }
        if changed {
            self.announce();
        }
    }

    // ---------- what a wallpaper page needs ----------

    pub fn scene(&self, key: &str) -> Value {
        let cfg = self.config();
        let rt = self.rt.lock().unwrap();
        let mon = rt.monitors.iter().find(|m| m.key == key);
        let slot = rt.slots.get(slot_key(&cfg.layout, key));
        let pinned = cfg.monitor(key).pinned.filter(|_| cfg.layout == "independent");
        let mut ids: Vec<&String> = vec![];
        match (&pinned, slot) {
            (Some(p), _) => ids.push(p),
            (None, Some(s)) => ids.extend(s.current.iter().chain(&s.beside)),
            _ => {}
        }
        let mut items: Vec<Value> = ids
            .into_iter()
            .filter_map(|id| cfg.library.iter().find(|i| &i.id == id))
            .map(|i| {
                let url = match i.kind {
                    Kind::Image | Kind::Video => format!("/{}/media/{}", self.token, i.id),
                    _ => i.media.clone(),
                };
                json!({ "id": i.id, "kind": i.kind, "url": url, "title": i.title, "credit": i.credit, "focus": i.focus, "width": i.width, "height": i.height })
            })
            .collect();
        if items.is_empty() {
            const SCENES: [&str; 4] = ["dusk", "aurora", "contours", "silk"];
            let nth = if cfg.layout == "independent" { rt.monitors.iter().position(|m| m.key == key).unwrap_or(0) } else { 0 };
            let scene = SCENES[nth % SCENES.len()];
            items.push(json!({ "id": format!("scene:{scene}"), "kind": "scene", "url": scene, "title": "", "focus": [0.5, 0.5], "width": 0, "height": 0 }));
        }
        let span = (cfg.layout == "span" && rt.monitors.len() > 1).then(|| {
            let on: Vec<_> = rt.monitors.iter().filter(|m| cfg.monitor(&m.key).enabled).collect();
            let x0 = on.iter().map(|m| m.x).min().unwrap_or(0);
            let y0 = on.iter().map(|m| m.y).min().unwrap_or(0);
            let x1 = on.iter().map(|m| m.x + m.width as i32).max().unwrap_or(1);
            let y1 = on.iter().map(|m| m.y + m.height as i32).max().unwrap_or(1);
            json!({ "x": x0, "y": y0, "width": x1 - x0, "height": y1 - y0 })
        });
        json!({
            "monitor": mon, "span": span, "items": items, "style": cfg.style_for(key),
            "paused": rt.paused.contains_key(key),
            "night": rt.night.then(|| json!({ "dim": cfg.night.dim, "warmth": cfg.night.warmth })),
            "performance": cfg.performance,
        })
    }

    // ---------- library ----------

    pub async fn add_links(self: &Arc<Self>, text: &str, modes: Vec<String>) -> Value {
        let links = resolve::split_links(text);
        let total = links.len();
        let (mut added, mut errors, mut feeds) = (0, vec![], 0);
        for (n, link) in links.into_iter().enumerate() {
            if let Some(app) = self.app.get() {
                let _ = app.emit("progress", json!({ "done": n, "total": total, "link": link }));
            }
            match resolve::resolve(&self.http, &link).await {
                Ok(r) => {
                    let feed_id = r.feed.map(|(url, name)| {
                        feeds += 1;
                        self.upsert_feed(url, name, &modes)
                    });
                    added += self.insert(r.items, &modes, feed_id.as_deref());
                }
                Err(why) => errors.push(json!({ "link": link, "reason": why })),
            }
        }
        self.settle();
        self.prefetch();
        json!({ "links": total, "added": added, "feeds": feeds, "errors": errors })
    }

    fn upsert_feed(&self, url: String, name: String, modes: &[String]) -> String {
        self.edit(|c| {
            if let Some(f) = c.feeds.iter_mut().find(|f| f.url == url) {
                f.synced = now();
                f.dismissed.clear();
                return f.id.clone();
            }
            let id = new_id();
            c.feeds.push(Feed { id: id.clone(), url, name, modes: modes.to_vec(), hours: 6, synced: now(), error: None, dismissed: vec![] });
            id
        })
    }

    fn insert(&self, found: Vec<Found>, modes: &[String], feed: Option<&str>) -> usize {
        self.edit(|c| {
            let mut have: HashSet<String> = c.library.iter().map(|i| i.media.clone()).collect();
            if let Some(f) = feed.and_then(|id| c.feeds.iter().find(|f| f.id == id)) {
                have.extend(f.dismissed.iter().cloned());
            }
            let mut n = 0;
            for f in found {
                if !have.insert(f.media.clone()) {
                    // Pasted again under another mode: file it there too.
                    if let Some(i) = c.library.iter_mut().find(|i| i.media == f.media) {
                        for m in modes {
                            if !i.modes.contains(m) {
                                i.modes.push(m.clone());
                            }
                        }
                    }
                    continue;
                }
                let modes = if modes.is_empty() {
                    f.modes.iter().filter(|m| c.modes.iter().any(|x| &x.id == *m)).cloned().collect()
                } else {
                    modes.to_vec()
                };
                n += 1;
                c.library.push(Item {
                    id: new_id(), kind: f.kind, src: f.src, media: f.media, fallback: f.fallback, thumb: f.thumb,
                    title: f.title, credit: f.credit, modes, favourite: false, hidden: false, focus: [0.5, 0.5],
                    width: f.width, height: f.height, feed: feed.map(Into::into), added: now(), error: None,
                });
            }
            n
        })
    }

    /// Puts back what the last removal took, and keeps anything added since.
    pub fn undo_removal(&self) -> bool {
        let Some(old) = self.undo.lock().unwrap().take() else { return false };
        self.edit(|c| {
            let newer: Vec<Item> = c.library.drain(..).filter(|i| !old.library.iter().any(|o| o.id == i.id)).collect();
            c.library = old.library.iter().cloned().chain(newer).collect();
            let newer: Vec<Feed> = c.feeds.drain(..).filter(|f| !old.feeds.iter().any(|o| o.id == f.id)).collect();
            c.feeds = old.feeds.iter().cloned().chain(newer).collect();
            for (k, m) in &old.monitors {
                if let Some(now) = c.monitors.get_mut(k).filter(|n| n.pinned.is_none()) {
                    now.pinned = m.pinned.clone();
                }
            }
        });
        self.settle();
        true
    }

    fn remember(&self) {
        *self.undo.lock().unwrap() = Some(self.config());
    }

    pub fn remove(&self, ids: &[String]) {
        self.remember();
        self.edit(|c| {
            unpin(c, ids);
            for i in c.library.iter().filter(|i| ids.contains(&i.id)) {
                if let Some(f) = i.feed.as_ref().and_then(|id| c.feeds.iter_mut().find(|f| &f.id == id)) {
                    f.dismissed.push(i.media.clone());
                }
            }
            c.library.retain(|i| !ids.contains(&i.id));
        });
        self.settle();
    }

    pub fn remove_feed(&self, id: &str, with_items: bool) {
        self.remember();
        self.edit(|c| {
            c.feeds.retain(|f| f.id != id);
            if with_items {
                c.library.retain(|i| i.feed.as_deref() != Some(id));
            } else {
                c.library.iter_mut().filter(|i| i.feed.as_deref() == Some(id)).for_each(|i| i.feed = None);
            }
        });
        self.settle();
    }

    pub async fn sync_feeds(self: &Arc<Self>, only: Option<String>) -> usize {
        let due: Vec<Feed> = self
            .config()
            .feeds
            .iter()
            .filter(|f| match &only {
                Some(id) => id == "all" || id == &f.id,
                None => now() - f.synced > f.hours as i64 * 3600,
            })
            .cloned()
            .collect();
        let mut added = 0;
        for f in due {
            let result = resolve::resolve(&self.http, &f.url).await;
            let error = result.as_ref().err().cloned();
            if let Ok(r) = result {
                added += self.insert(r.items, &f.modes, Some(&f.id));
            }
            self.edit(|c| {
                if let Some(x) = c.feeds.iter_mut().find(|x| x.id == f.id) {
                    x.synced = now();
                    x.error = error;
                }
            });
        }
        self.settle();
        added
    }

    // ---------- media ----------

    /// A file on disk for this item, downloading if necessary.
    pub async fn media_path(&self, id: &str) -> Result<PathBuf, String> {
        let item = self.item(id).ok_or("No such item")?;
        if !item.media.starts_with("http") {
            let p = PathBuf::from(&item.media);
            return if p.is_file() { Ok(p) } else { Err("The file was moved or deleted.".into()) };
        }
        let path = match (self.cache.fetch(&item.media).await, &item.fallback) {
            (Err(_), Some(fb)) => self.cache.fetch(fb).await?,
            (r, _) => r?,
        };
        if item.kind == Kind::Image {
            if let Some((w, h)) = cache::image_size(&path).filter(|s| *s != (item.width, item.height)) {
                // Quiet edit: size only steers later choices.
                if let Some(i) = Arc::make_mut(&mut self.cfg.write().unwrap()).library.iter_mut().find(|i| i.id == id) {
                    (i.width, i.height) = (w, h);
                }
                *self.dirty.lock().unwrap() = true;
            }
        }
        Ok(path)
    }

    pub fn item(&self, id: &str) -> Option<Item> {
        self.cfg.read().unwrap().library.iter().find(|i| i.id == id).cloned()
    }

    /// A page could not show an item: set it aside and move on.
    pub fn report(&self, id: &str, why: &str) {
        // Being offline would otherwise mark the whole library as broken.
        let failures = {
            let mut rt = self.rt.lock().unwrap();
            rt.failures += 1;
            rt.failures
        };
        if failures > 5 {
            log::warn!("many items failing in a row, probably offline; keeping {id}");
            return;
        }
        self.edit(|c| {
            if let Some(i) = c.library.iter_mut().find(|i| i.id == id) {
                i.error = Some(why.chars().take(160).collect());
            }
        });
        self.settle();
    }

    pub fn shown_ok(&self) {
        self.rt.lock().unwrap().failures = 0;
    }

    fn prefetch(self: &Arc<Self>) {
        let ids: Vec<String> = {
            let rt = self.rt.lock().unwrap();
            rt.slots.values().filter_map(|s| s.upcoming.clone()).collect()
        };
        for id in ids {
            if self.item(&id).is_some_and(|i| i.kind == Kind::Image) {
                let e = self.clone();
                tauri::async_runtime::spawn(async move { e.media_path(&id).await });
            }
        }
    }

    // ---------- clockwork ----------

    fn refresh_pauses(&self) -> bool {
        let cfg = self.config();
        let perf = &cfg.performance;
        let mons = self.monitors();
        let user = self.is_paused();
        let locked = (perf.pause_when_locked || cfg.rotation.change_on_unlock) && platform::is_locked();
        let global = if user {
            Some("paused")
        } else if perf.pause_when_locked && locked {
            Some("locked")
        } else if perf.pause_on_battery && platform::on_battery() {
            Some("battery")
        } else if self.rest_app_open.load(Ordering::Relaxed) {
            Some("app")
        } else {
            None
        };
        let covered = if global.is_none() { platform::covered(&mons, &perf.pause_when_covered) } else { vec![] };
        let next: BTreeMap<String, String> = mons
            .iter()
            .filter_map(|m| {
                let why = global.or_else(|| covered.contains(&m.key).then_some("covered"))?;
                Some((m.key.clone(), why.to_string()))
            })
            .collect();
        let mut rt = self.rt.lock().unwrap();
        let changed = rt.paused != next;
        for m in &mons {
            // A paused or battery-saving wallpaper is still in view, so it stays.
            if next.get(&m.key).is_some_and(|w| w == "covered" || w == "locked") {
                rt.unseen.entry(m.key.clone()).or_insert_with(Instant::now);
            } else {
                rt.unseen.remove(&m.key);
            }
        }
        rt.paused = next;
        let unlocked = rt.locked && !locked;
        rt.locked = locked;
        drop(rt);
        if unlocked && cfg.rotation.change_on_unlock {
            self.next(None);
        }
        changed
    }

    /// Called once a second.
    pub fn tick(self: &Arc<Self>) {
        let cfg = self.config();
        let pauses_changed = self.refresh_pauses();

        let t = Local::now();
        let minute = t.hour() * 60 + t.minute();
        let night_changed = {
            let night = cfg.night.active(minute);
            std::mem::replace(&mut self.rt.lock().unwrap().night, night) != night
        };
        let wanted = cfg.scheduled_mode(t.weekday().num_days_from_monday() as u8, minute).map(String::from);
        let switch = {
            // Only act when the schedule moves on, so a mode picked by hand stays.
            let mut rt = self.rt.lock().unwrap();
            let moved = rt.scheduled != wanted;
            rt.scheduled = wanted.clone();
            wanted.filter(|m| moved && *m != cfg.active_mode)
        };
        if let Some(m) = switch {
            self.set_mode(&m);
        }

        let mut changed = false;
        {
            let mut rt = self.rt.lock().unwrap();
            let mut seen = HashSet::new();
            for m in rt.monitors.clone() {
                let sk = slot_key(&cfg.layout, &m.key).to_string();
                if !seen.insert(sk.clone()) {
                    continue;
                }
                // A shared slot only rests when every monitor using it rests.
                let resting = if sk == SHARED { rt.paused.len() == rt.monitors.len() } else { rt.paused.contains_key(&m.key) };
                let Some(slot) = rt.slots.get_mut(&sk) else { continue };
                if resting {
                    slot.due = slot.due.map(|d| d + Duration::from_secs(1));
                } else if slot.due.is_some_and(|d| d <= Instant::now()) {
                    if cfg.pool(&slot.mode).len() > 1 || slot.current.is_none() {
                        self.advance(&mut rt, &cfg, &m.key);
                        changed = true;
                    } else {
                        slot.due = Some(Instant::now() + Duration::from_secs(cfg.seconds_for(&m.key)));
                    }
                }
            }
        }
        if changed {
            self.prefetch();
        }
        if changed || pauses_changed || night_changed {
            self.announce();
        }
        self.flush();
    }

    /// Cached picture per monitor, for setting the ordinary system wallpaper.
    pub async fn stills(&self) -> Vec<(MonitorInfo, PathBuf)> {
        let cfg = self.config();
        let picks: Vec<(MonitorInfo, String)> = {
            let rt = self.rt.lock().unwrap();
            rt.monitors
                .iter()
                .filter(|m| cfg.monitor(&m.key).enabled)
                .filter_map(|m| {
                    let pinned = cfg.monitor(&m.key).pinned.filter(|_| cfg.layout == "independent");
                    pinned.or_else(|| rt.slots.get(slot_key(&cfg.layout, &m.key))?.current.clone()).map(|id| (m.clone(), id))
                })
                .collect()
        };
        let mut out = vec![];
        for (m, id) in picks {
            if self.item(&id).is_some_and(|i| i.kind == Kind::Image) {
                if let Ok(p) = self.media_path(&id).await {
                    out.push((m, p));
                }
            }
        }
        out
    }
}

/// A picture that is gone or hidden may not stay fixed to a monitor.
fn unpin(c: &mut Config, ids: &[String]) {
    c.monitors.values_mut().filter(|m| m.pinned.as_ref().is_some_and(|p| ids.contains(p))).for_each(|m| m.pinned = None);
}

fn slot_key<'a>(layout: &str, key: &'a str) -> &'a str {
    if layout == "independent" { key } else { SHARED }
}

/// Next item for a slot. Shuffle deals from a bag so nothing repeats early.
fn draw(cfg: &Config, slot: &mut Slot, mode: &str) -> Option<String> {
    let pool = cfg.pool(mode);
    let ids: Vec<&str> = pool.iter().map(|i| i.id.as_str()).collect();
    if ids.is_empty() {
        return None;
    }
    if cfg.rotation.order == "shuffle" {
        slot.bag.retain(|b| ids.contains(&b.as_str()));
        if slot.bag.is_empty() {
            for i in &pool {
                let copies = if cfg.rotation.favourites_often && i.favourite && mode != "favourites" { 2 } else { 1 };
                slot.bag.extend(std::iter::repeat_n(i.id.clone(), copies));
            }
            slot.bag.shuffle(&mut rand::rng());
            // Avoid the same picture twice across a reshuffle.
            if ids.len() > 1 && slot.bag.last() == slot.current.as_ref() {
                slot.bag.rotate_right(1);
            }
        }
        return slot.bag.pop();
    }
    let mut order: Vec<&&Item> = pool.iter().collect();
    if cfg.rotation.order == "newest" {
        order.sort_by_key(|i| std::cmp::Reverse(i.added));
    }
    let at = slot.current.as_ref().and_then(|c| order.iter().position(|i| &i.id == c));
    Some(order[at.map_or(0, |a| (a + 1) % order.len())].id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(n: usize, order: &str) -> Config {
        let lib: Vec<Value> = (0..n)
            .map(|i| json!({"id": format!("i{i}"), "kind": "image", "src": "", "media": format!("m{i}"), "added": i, "favourite": i == 0}))
            .collect();
        Config::from_value(json!({"library": lib, "rotation": {"order": order, "favouritesOften": false}})).unwrap()
    }

    #[test]
    fn shuffle_shows_everything_before_repeating() {
        let (c, mut s) = (cfg(20, "shuffle"), Slot::default());
        for _ in 0..5 {
            let round: HashSet<_> = (0..20).map(|_| { let p = draw(&c, &mut s, "all"); s.current = p.clone(); p.unwrap() }).collect();
            assert_eq!(round.len(), 20);
        }
    }

    #[test]
    fn shuffle_never_repeats_back_to_back() {
        let (c, mut s) = (cfg(2, "shuffle"), Slot::default());
        for _ in 0..200 {
            let p = draw(&c, &mut s, "all");
            assert_ne!(p, s.current);
            s.current = p;
        }
    }

    #[test]
    fn sequence_and_newest_wrap() {
        let mut s = Slot { current: Some("i2".into()), ..Default::default() };
        assert_eq!(draw(&cfg(3, "sequence"), &mut s, "all").unwrap(), "i0");
        assert_eq!(draw(&cfg(3, "newest"), &mut s, "all").unwrap(), "i1");
    }

    #[test]
    fn empty_mode_draws_nothing() {
        assert_eq!(draw(&cfg(3, "shuffle"), &mut Slot::default(), "cars"), None);
    }

    fn engine(name: &str) -> Arc<Engine> {
        let d = std::env::temp_dir().join(format!("pasteup-test-{name}-{}", new_id()));
        let e = Engine::new(d.join("c"), d.join("k"));
        let m = |k: &str, x| MonitorInfo { key: k.into(), name: k.into(), x, y: 0, width: 100, height: 100, scale: 1.0, primary: x == 0 };
        e.set_monitors(vec![m("A", 0), m("B", 100)]);
        e
    }

    #[test]
    fn next_and_previous_return_to_the_same_picture() {
        let e = engine("hist");
        e.edit(|c| c.library = cfg(6, "sequence").library);
        e.settle();
        let first = e.scene("A")["items"][0]["id"].clone();
        e.next(Some("A"));
        assert_ne!(e.scene("A")["items"][0]["id"], first);
        e.previous(Some("A"));
        assert_eq!(e.scene("A")["items"][0]["id"], first);
    }

    #[test]
    fn same_layout_shows_one_picture_everywhere() {
        let e = engine("same");
        e.edit(|c| { c.library = cfg(9, "shuffle").library; c.layout = "same".into() });
        e.settle();
        for _ in 0..5 {
            e.next(None);
            assert_eq!(e.scene("A")["items"][0]["id"], e.scene("B")["items"][0]["id"]);
        }
    }

    #[test]
    fn removed_board_pins_stay_removed() {
        let e = engine("feed");
        let id = e.upsert_feed("https://x/y".into(), "Y".into(), &[]);
        let f = |m: &str| Found { kind: Kind::Image, src: m.into(), media: m.into(), fallback: None, thumb: None, title: "".into(), credit: "".into(), width: 0, height: 0, modes: vec![] };
        assert_eq!(e.insert(vec![f("a"), f("b")], &[], Some(&id)), 2);
        e.remove(&[e.config().library[0].id.clone()]);
        assert_eq!(e.insert(vec![f("a"), f("b"), f("c")], &[], Some(&id)), 1);
    }

    #[test]
    fn a_removal_can_be_undone() {
        let e = engine("undo");
        e.edit(|c| c.library = cfg(4, "sequence").library);
        e.edit(|c| drop(c.monitors.insert("A".into(), crate::config::MonitorCfg { pinned: Some("i1".into()), ..Default::default() })));
        e.remove(&["i1".into(), "i2".into()]);
        assert_eq!((e.config().library.len(), e.config().monitor("A").pinned), (2, None));
        e.edit(|c| { let mut n = c.library[0].clone(); n.id = "new".into(); c.library.push(n) });
        assert!(e.undo_removal());
        let ids: Vec<String> = e.config().library.iter().map(|i| i.id.clone()).collect();
        assert_eq!(ids, ["i0", "i1", "i2", "i3", "new"]);
        assert_eq!(e.config().monitor("A").pinned.as_deref(), Some("i1"));
        assert!(!e.undo_removal());
    }

    #[test]
    fn viewers_are_counted_while_they_live() {
        let e = engine("viewers");
        let (a, b) = (Viewer::new(&e, "A"), Viewer::new(&e, "A"));
        assert_eq!(e.viewers("A"), 2);
        drop((a, b));
        assert_eq!(e.viewers("A"), 0);
    }

    #[test]
    fn empty_library_still_has_something_to_show() {
        assert_eq!(engine("empty").scene("A")["items"][0]["kind"], "scene");
    }
}
