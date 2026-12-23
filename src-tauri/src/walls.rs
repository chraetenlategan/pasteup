//! One borderless web view per monitor, kept in step with the configuration.

use crate::{engine::Engine, platform::{self, MonitorInfo}};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::{Duration, Instant}};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub fn read_monitors(app: &AppHandle) -> Vec<MonitorInfo> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    let mut v: Vec<MonitorInfo> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let raw = m.name().cloned().unwrap_or_else(|| format!("Monitor {}", i + 1));
            MonitorInfo {
                name: raw.trim_start_matches(r"\\.\").replace("DISPLAY", "Screen "),
                key: raw,
                x: m.position().x,
                y: m.position().y,
                width: m.size().width,
                height: m.size().height,
                scale: m.scale_factor(),
                primary: Some(*m.position()) == primary,
            }
        })
        .collect();
    v.sort_by_key(|m| (m.x, m.y));
    v
}

/// A page that has not listened for this long is taken to be gone.
const SILENCE: Duration = Duration::from_secs(40);

#[derive(Default)]
pub struct Walls {
    open: BTreeMap<String, (MonitorInfo, WebviewWindow)>,
    /// When each page was last known to be listening.
    heard: BTreeMap<String, Instant>,
    serial: u32,
    stills: Vec<PathBuf>,
}

impl Walls {
    pub async fn sync(&mut self, app: &AppHandle, engine: &Arc<Engine>) {
        let cfg = engine.config();
        let live = cfg.performance.renderer == "live" && platform::caps_cached().live;

        if self.open.values().any(|(_, w)| !platform::is_attached(w)) {
            log::info!("desktop restarted, hanging wallpaper again");
            platform::forget_window_state();
            self.close_all(app);
            crate::commands::apply_desktop(app, engine);
        }
        // A page whose browser process crashed goes silent: hang a fresh one.
        for (k, (_, w)) in &self.open {
            let heard = self.heard.entry(k.clone()).or_insert_with(Instant::now);
            if engine.viewers(k) > 0 {
                *heard = Instant::now();
            } else if heard.elapsed() > SILENCE {
                log::warn!("the wallpaper on {k} stopped answering, hanging it again");
                let _ = w.destroy();
            }
        }
        let heard = &self.heard;
        self.open.retain(|k, _| heard.get(k).is_none_or(|t| t.elapsed() <= SILENCE));
        let open = &self.open;
        self.heard.retain(|k, _| open.contains_key(k));

        // Out of sight for long enough, a page is closed to give its memory back.
        let keep = |m: &MonitorInfo| cfg.monitor(&m.key).enabled && !engine.long_unseen(&m.key, cfg.performance.release_after);
        let wanted: Vec<MonitorInfo> = if live { engine.monitors().into_iter().filter(keep).collect() } else { vec![] };
        let stale: Vec<String> = self.open.iter().filter(|(_, (m, _))| !wanted.contains(m)).map(|(k, _)| k.clone()).collect();
        for k in stale {
            if let Some((_, w)) = self.open.remove(&k) {
                let _ = w.destroy();
            }
        }
        for m in wanted {
            if self.open.contains_key(&m.key) {
                continue;
            }
            match self.hang(app, engine, &m).await {
                Ok(w) => {
                    self.open.insert(m.key.clone(), (m, w));
                }
                Err(e) => log::error!("could not hang wallpaper on {}: {e}", m.name),
            }
        }

        if !live || cfg.desktop.mirror_to_system {
            let stills = engine.stills().await;
            let files: Vec<PathBuf> = stills.iter().map(|s| s.1.clone()).collect();
            if files != self.stills && !files.is_empty() {
                self.stills = files;
                let r = tauri::async_runtime::spawn_blocking(move || platform::set_still(&stills)).await;
                if let Ok(Err(e)) = r {
                    log::warn!("system wallpaper: {e}");
                }
            }
        }
    }

    fn close_all(&mut self, app: &AppHandle) {
        for (_, (_, w)) in std::mem::take(&mut self.open) {
            let _ = app.get_webview_window(w.label()).map(|w| w.destroy());
        }
    }

    async fn hang(&mut self, app: &AppHandle, engine: &Arc<Engine>, m: &MonitorInfo) -> Result<WebviewWindow, String> {
        self.serial += 1;
        let q: String = url::form_urlencoded::byte_serialize(m.key.as_bytes()).collect();
        let url = format!("{}/app/player/index.html?monitor={q}", engine.base_url());
        let b = WebviewWindowBuilder::new(app, format!("wall-{}", self.serial), WebviewUrl::External(url.parse().map_err(|_| "bad url")?))
            .title("Pasteup wallpaper")
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .position(m.x as f64 / m.scale, m.y as f64 / m.scale)
            .inner_size(m.width as f64 / m.scale, m.height as f64 / m.scale);
        #[cfg(windows)]
        let b = b.additional_browser_args(&crate::browser_args());
        let w = b.build().map_err(|e| e.to_string())?;

        let (tx, rx) = tokio::sync::oneshot::channel();
        let (win, mon) = (w.clone(), m.clone());
        app.run_on_main_thread(move || {
            let _ = tx.send(platform::attach(&win, &mon));
        })
        .map_err(|e| e.to_string())?;
        match rx.await.map_err(|e| e.to_string()).and_then(|r| r) {
            Ok(()) => Ok(w),
            Err(e) => {
                let _ = w.destroy();
                Err(e)
            }
        }
    }
}
