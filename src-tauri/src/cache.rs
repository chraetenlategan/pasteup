//! Keeps downloaded pictures and videos on disk so they are fetched once,
//! and so the wallpaper page may read their pixels (needed for water effects).

use futures_util::StreamExt;
use reqwest::Client;
use std::{
    collections::{hash_map::DefaultHasher, HashMap},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};
use tokio::io::AsyncWriteExt;

const MAX_FILE: u64 = 1024 * 1024 * 1024;

pub struct Cache {
    dir: PathBuf,
    http: Client,
    busy: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

fn key(url: &str) -> String {
    let mut h = DefaultHasher::new();
    url.hash(&mut h);
    format!("{:016x}", h.finish())
}

impl Cache {
    pub fn new(dir: PathBuf, http: Client) -> Self {
        let _ = fs::create_dir_all(dir.join("thumbs"));
        Self { dir, http, busy: Mutex::default() }
    }

    fn file(&self, url: &str) -> PathBuf {
        self.dir.join(key(url))
    }

    /// Path if already on disk; marks it as recently used.
    pub fn have(&self, url: &str) -> Option<PathBuf> {
        let p = self.file(url);
        let f = fs::File::options().append(true).open(&p).ok()?;
        let _ = f.set_modified(SystemTime::now());
        Some(p)
    }

    /// Downloads once even if several callers ask at the same time.
    pub async fn fetch(&self, url: &str) -> Result<PathBuf, String> {
        if let Some(p) = self.have(url) {
            return Ok(p);
        }
        let k = key(url);
        let lock = self.busy.lock().unwrap().entry(k.clone()).or_default().clone();
        let _guard = lock.lock().await;
        if let Some(p) = self.have(url) {
            return Ok(p);
        }
        let result = self.download(url).await;
        self.busy.lock().unwrap().remove(&k);
        result
    }

    async fn download(&self, url: &str) -> Result<PathBuf, String> {
        let r = self.http.get(url).send().await.map_err(|_| "Could not reach the site.".to_string())?;
        if !r.status().is_success() {
            return Err(format!("The picture is no longer there (error {}).", r.status().as_u16()));
        }
        let ctype = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("");
        if ctype.starts_with("text/") || ctype.contains("json") {
            return Err("The link opens a web page, not a picture.".into());
        }
        if r.content_length().unwrap_or(0) > MAX_FILE {
            return Err("The file is larger than 1 GB.".into());
        }
        let path = self.file(url);
        let part = path.with_extension("part");
        let mut out = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
        let (mut stream, mut size) = (r.bytes_stream(), 0u64);
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| "The download was cut off.".to_string())?;
            size += chunk.len() as u64;
            if size > MAX_FILE {
                drop(out);
                let _ = fs::remove_file(&part);
                return Err("The file is larger than 1 GB.".into());
            }
            out.write_all(&chunk).await.map_err(|e| e.to_string())?;
        }
        out.flush().await.map_err(|e| e.to_string())?;
        drop(out);
        fs::rename(&part, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }

    /// A small JPEG for the library grid.
    pub async fn thumb(&self, id: &str, source: PathBuf) -> Result<PathBuf, String> {
        let out = self.dir.join("thumbs").join(format!("{}.jpg", key(id)));
        if out.exists() {
            return Ok(out);
        }
        let o = out.clone();
        tokio::task::spawn_blocking(move || {
            let img = open_image(&source)?.thumbnail(480, 480).to_rgb8();
            img.save(&o).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(out)
    }

    fn files(&self) -> Vec<(PathBuf, u64, SystemTime)> {
        fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                (m.is_file() && e.path().extension().is_none_or(|x| x != "part")).then(|| (e.path(), m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
            })
            .collect()
    }

    pub fn size(&self) -> u64 {
        let thumbs: u64 = fs::read_dir(self.dir.join("thumbs")).into_iter().flatten().flatten().filter_map(|e| Some(e.metadata().ok()?.len())).sum();
        self.files().iter().map(|f| f.1).sum::<u64>() + thumbs
    }

    pub fn clear(&self) {
        self.prune(0);
        for e in fs::read_dir(self.dir.join("thumbs")).into_iter().flatten().flatten() {
            let _ = fs::remove_file(e.path());
        }
    }

    /// Drops the least recently used files until under the limit.
    pub fn prune(&self, limit: u64) {
        let mut files = self.files();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        files.sort_by_key(|f| f.2);
        for (p, len, _) in files {
            if total <= limit {
                break;
            }
            if fs::remove_file(p).is_ok() {
                total -= len;
            }
        }
    }
}

/// Cached files have no extension, so go by content.
pub fn open_image(path: &Path) -> Result<image::DynamicImage, String> {
    image::ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string())?.decode().map_err(|e| e.to_string())
}

pub fn image_size(path: &Path) -> Option<(u32, u32)> {
    image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()
}

pub fn sniff(path: &Path) -> &'static str {
    use std::io::Read;
    let mut b = [0u8; 16];
    let _ = fs::File::open(path).and_then(|mut f| f.read(&mut b));
    match &b {
        [0xff, 0xd8, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [b'B', b'M', ..] => "image/bmp",
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "video/webm",
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', ..] => "image/avif",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "video/mp4",
        _ => "application/octet-stream",
    }
}
