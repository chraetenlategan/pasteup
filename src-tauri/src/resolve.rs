//! Turns whatever the user pastes into things that can be shown.

use crate::config::Kind;
use regex::Regex;
use reqwest::{header, Client, Response};
use serde_json::Value;
use std::{path::Path, sync::LazyLock, time::Duration};
use url::Url;

const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp"];
const VIDEO_EXT: &[&str] = &["mp4", "webm", "m4v", "mov", "ogv"];
pub const SCENES: &[&str] = &["aurora", "silk", "starfield", "contours", "dusk", "lava"];
const PAGE_LIMIT: usize = 6 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub kind: Kind,
    pub src: String,
    pub media: String,
    pub fallback: Option<String>,
    pub thumb: Option<String>,
    pub title: String,
    pub credit: String,
    pub width: u32,
    pub height: u32,
    /// Mode names suggested by a collection.
    pub modes: Vec<String>,
}

impl Found {
    fn new(kind: Kind, src: &str, media: impl Into<String>) -> Self {
        Found {
            kind, src: src.into(), media: media.into(), fallback: None, thumb: None,
            title: String::new(), credit: String::new(), width: 0, height: 0, modes: vec![],
        }
    }
}

pub struct Resolved {
    pub items: Vec<Found>,
    /// Set when the link is a board or collection worth re-checking: (url, name).
    pub feed: Option<(String, String)>,
}

pub fn client() -> Client {
    Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        .build()
        .expect("http client")
}

/// Splits pasted text into links and paths, one per line or space separated.
pub fn split_links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in text.lines().map(|l| l.trim().trim_matches('"')).filter(|l| !l.is_empty()) {
        if Path::new(line).is_absolute() {
            out.push(line.into());
            continue;
        }
        for w in line.split(|c: char| c.is_whitespace() || c == ',' && !line.contains("http")) {
            let w = w.trim_matches(|c: char| matches!(c, '"' | '\'' | '<' | '>' | '(' | ')' | ','));
            if !w.is_empty() {
                out.push(w.into());
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|l| seen.insert(l.clone()));
    out
}

fn ext_of(path: &str) -> String {
    path.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

fn kind_of_ext(ext: &str) -> Option<Kind> {
    if IMAGE_EXT.contains(&ext) {
        Some(Kind::Image)
    } else if VIDEO_EXT.contains(&ext) {
        Some(Kind::Video)
    } else {
        None
    }
}

pub async fn resolve(http: &Client, link: &str) -> Result<Resolved, String> {
    if let Some(scene) = link.strip_prefix("scene:") {
        return if SCENES.contains(&scene) {
            let mut f = Found::new(Kind::Scene, link, scene);
            f.title = scene[..1].to_uppercase() + &scene[1..];
            Ok(Resolved { items: vec![f], feed: None })
        } else {
            Err(format!("There is no scene called “{scene}”."))
        };
    }
    if Path::new(link).is_absolute() {
        return local(Path::new(link)).map(|items| Resolved { items, feed: None });
    }
    let full = if link.contains("://") { link.to_string() } else { format!("https://{link}") };
    let url = Url::parse(&full).map_err(|_| "That is not a link or a file path.".to_string())?;
    remote(http, url).await
}

fn local(path: &Path) -> Result<Vec<Found>, String> {
    let one = |p: &Path| -> Option<Found> {
        let s = p.to_string_lossy();
        let kind = kind_of_ext(&ext_of(&s.replace('\\', "/")))?;
        let mut f = Found::new(kind, &s, s.to_string());
        f.title = p.file_stem()?.to_string_lossy().into();
        Some(f)
    };
    if path.is_dir() {
        let mut v: Vec<Found> = std::fs::read_dir(path)
            .map_err(|e| format!("Could not open the folder: {e}"))?
            .flatten()
            .filter(|e| e.path().is_file())
            .filter_map(|e| one(&e.path()))
            .collect();
        v.sort_by(|a, b| a.src.cmp(&b.src));
        return if v.is_empty() { Err("No pictures or videos in that folder.".into()) } else { Ok(v) };
    }
    if !path.is_file() {
        return Err("No file at that path.".into());
    }
    one(path).map(|f| vec![f]).ok_or_else(|| "That file type cannot be shown. Use JPG, PNG, WebP, GIF, MP4 or WebM.".into())
}

async fn get(http: &Client, url: &str) -> Result<Response, String> {
    let r = http.get(url).send().await.map_err(|e| {
        if e.is_timeout() { "The site took too long to answer.".to_string() } else { "Could not reach the site.".to_string() }
    })?;
    match r.status().as_u16() {
        200..=299 => Ok(r),
        401 | 403 => Err("The site refused access. The link may be private.".into()),
        404 | 410 => Err("Nothing found at that link.".into()),
        s => Err(format!("The site answered with error {s}.")),
    }
}

async fn text(mut r: Response) -> Result<String, String> {
    let mut buf = vec![];
    while let Some(c) = r.chunk().await.map_err(|e| e.to_string())? {
        buf.extend_from_slice(&c);
        if buf.len() > PAGE_LIMIT {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&buf).into())
}

fn is_pinterest(host: &str) -> bool {
    host == "pin.it" || host.split('.').any(|p| p == "pinterest")
}

async fn remote(http: &Client, mut url: Url) -> Result<Resolved, String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Only http and https links work.".into());
    }
    let host = url.host_str().unwrap_or("").trim_start_matches("www.").to_string();
    let single = |f: Found| Ok(Resolved { items: vec![f], feed: None });

    if host == "pin.it" {
        let r = get(http, url.as_str()).await?;
        url = r.url().clone();
        if !is_pinterest(url.host_str().unwrap_or("")) {
            return Err("That short link does not lead to a pin.".into());
        }
    }
    if url.host_str().is_some_and(is_pinterest) {
        return pinterest(http, &url).await;
    }
    if let Some(id) = youtube_id(&url) {
        return single(youtube(http, url.as_str(), &id).await);
    }
    if host.ends_with("youtube.com") {
        return Err("Paste the link of a YouTube video or playlist, not a channel.".into());
    }
    if host == "github.com" && url.path().contains("/blob/") {
        url = Url::parse(&format!("https://raw.githubusercontent.com{}", url.path().replacen("/blob/", "/", 1))).unwrap();
    }
    if host == "i.pinimg.com" {
        return single(pinimg(url.as_str(), url.as_str()));
    }
    if ext_of(url.path()) == "json" {
        return collection(http, &url).await;
    }
    if let Some(kind) = kind_of_ext(&ext_of(url.path())) {
        // Wikimedia "File:" pages end in .jpg but are HTML; let those fall through.
        if !url.path().contains("/wiki/") {
            let mut f = Found::new(kind, url.as_str(), url.as_str());
            f.title = title_from_path(&url);
            return single(f);
        }
    }

    let r = get(http, url.as_str()).await?;
    let ctype = r.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if ctype.starts_with("image/") || ctype.starts_with("video/") {
        let kind = if ctype.starts_with("image/") { Kind::Image } else { Kind::Video };
        if ctype.contains("svg") {
            return Err("SVG pictures cannot be used as wallpaper.".into());
        }
        let mut f = Found::new(kind, url.as_str(), url.as_str());
        f.title = title_from_path(&url);
        return single(f);
    }
    if ctype.contains("json") {
        return collection(http, &url).await;
    }
    let base = r.url().clone();
    let page = text(r).await?;
    let title = meta(&page, "og:title").unwrap_or_default();
    let join = |s: String| base.join(&s).ok().map(|u| u.to_string());
    let image = meta(&page, "og:image").and_then(join);
    if let Some(v) = meta(&page, "og:video").and_then(join).filter(|v| Url::parse(v).is_ok_and(|u| VIDEO_EXT.contains(&ext_of(u.path()).as_str()))) {
        let mut f = Found::new(Kind::Video, url.as_str(), v);
        f.thumb = image;
        f.title = title;
        return single(f);
    }
    match image {
        Some(i) => {
            let mut f = Found::new(Kind::Image, url.as_str(), i);
            f.title = title;
            single(f)
        }
        None => Err("No picture or video found on that page. Try the direct image link.".into()),
    }
}

fn title_from_path(url: &Url) -> String {
    let name = url.path().rsplit('/').next().unwrap_or("");
    let name = name.rsplit_once('.').map_or(name, |(n, _)| n);
    let bytes = url::form_urlencoded::parse(format!("x={}", name.replace('+', " ")).as_bytes()).next().map(|(_, v)| v.into_owned());
    bytes.unwrap_or_default().replace(['_', '-'], " ").chars().take(80).collect()
}

/// Reads a `<meta>` value whatever order its attributes come in.
fn meta(page: &str, key: &str) -> Option<String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<meta\s[^>]*>").unwrap());
    static CONTENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)content\s*=\s*(?:"([^"]*)"|'([^']*)')"#).unwrap());
    TAG.find_iter(page)
        .map(|m| m.as_str())
        .filter(|t| t.contains(&format!("\"{key}\"")) || t.contains(&format!("'{key}'")))
        .find_map(|t| CONTENT.captures(t).and_then(|c| c.get(1).or(c.get(2))).map(|m| unescape(m.as_str())))
        .filter(|s| !s.is_empty())
}

fn unescape(s: &str) -> String {
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#(x?)([0-9a-fA-F]+);").unwrap());
    NUM.replace_all(s, |c: &regex::Captures| {
        u32::from_str_radix(&c[2], if c[1].is_empty() { 10 } else { 16 }).ok().and_then(char::from_u32).unwrap_or(' ').to_string()
    })
    .replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

// ---------- YouTube ----------

/// A video id, or `playlist:<id>`.
pub fn youtube_id(url: &Url) -> Option<String> {
    let host = url.host_str()?.trim_start_matches("www.").trim_start_matches("m.").trim_start_matches("music.");
    let q = |k: &str| url.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.into_owned());
    let mut seg = url.path_segments()?;
    let id = match host {
        "youtu.be" => seg.next().map(str::to_string),
        "youtube.com" | "youtube-nocookie.com" => match seg.next()? {
            "watch" => q("v"),
            "shorts" | "embed" | "live" | "v" => seg.next().map(str::to_string),
            "playlist" => return q("list").filter(|l| safe_id(l)).map(|l| format!("playlist:{l}")),
            _ => None,
        },
        _ => None,
    }?;
    (safe_id(&id) && id.len() == 11).then_some(id)
}

fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

async fn youtube(http: &Client, src: &str, id: &str) -> Found {
    let mut f = Found::new(Kind::Youtube, src, id);
    f.title = "YouTube video".into();
    if !id.starts_with("playlist:") {
        f.thumb = Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
    }
    let page = match id.strip_prefix("playlist:") {
        Some(l) => format!("https://www.youtube.com/playlist?list={l}"),
        None => format!("https://www.youtube.com/watch?v={id}"),
    };
    // Only for the title; the video still works if this fails.
    if let Ok(r) = get(http, &format!("https://www.youtube.com/oembed?format=json&url={page}")).await {
        if let Ok(v) = r.text().await.map_err(|_| ()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|_| ())) {
            f.title = v["title"].as_str().unwrap_or(&f.title).to_string();
            f.credit = v["author_name"].as_str().unwrap_or("").to_string();
            f.thumb = f.thumb.or_else(|| v["thumbnail_url"].as_str().map(Into::into));
        }
    }
    f
}

// ---------- Pinterest ----------

/// Any pinimg size, upgraded to the original with a safe fallback.
fn pinimg(src: &str, img: &str) -> Found {
    static SIZE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(i\.pinimg\.com)/(?:\d+x\d*[^/]*|originals)/").unwrap());
    let sized = |s: &str| SIZE.replace(img, format!("$1/{s}/")).into_owned();
    let mut f = Found::new(Kind::Image, src, sized("originals"));
    f.fallback = Some(sized("736x"));
    f.thumb = Some(sized("236x"));
    f
}

enum Pin {
    One(String),
    Board { user: String, board: String },
    User(String),
}

fn parse_pinterest(url: &Url) -> Option<Pin> {
    let seg: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    match seg.as_slice() {
        ["pin", id, ..] => Some(Pin::One(id.rsplit("--").next()?.to_string())),
        ["search" | "ideas" | "today" | "explore" | "login" | "settings" | "business", ..] => None,
        [user] => Some(Pin::User(user.to_string())),
        [user, "_saved" | "_created" | "_pins", ..] => Some(Pin::User(user.to_string())),
        [user, board, ..] => Some(Pin::Board { user: user.to_string(), board: board.trim_end_matches(".rss").to_string() }),
        _ => None,
    }
}

async fn widget(http: &Client, path: &str) -> Result<Value, String> {
    let r = get(http, &format!("https://widgets.pinterest.com/v3/pidgets/{path}")).await?;
    serde_json::from_str(&text(r).await?).map_err(|_| "Pinterest sent an answer that could not be read.".into())
}

async fn pinterest(http: &Client, url: &Url) -> Result<Resolved, String> {
    match parse_pinterest(url) {
        Some(Pin::One(id)) => {
            if id.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(v) = widget(http, &format!("pins/info/?pin_ids={id}")).await {
                    if let Some(f) = pin_from_json(http, &v["data"][0], url.as_str()).await {
                        return Ok(Resolved { items: vec![f], feed: None });
                    }
                }
            }
            let page = text(get(http, url.as_str()).await?).await?;
            let img = meta(&page, "og:image").filter(|i| i.contains("pinimg.com")).ok_or("That pin is private or was deleted.")?;
            let mut f = pinimg(url.as_str(), &img);
            f.title = meta(&page, "og:title").unwrap_or_default();
            Ok(Resolved { items: vec![f], feed: None })
        }
        Some(Pin::Board { user, board }) => {
            let v = widget(http, &format!("boards/{user}/{board}/pins/")).await
                .map_err(|_| "Could not read that board. Secret boards cannot be used; check it is public.".to_string())?;
            let name = v["data"]["board"]["name"].as_str().map(unescape).unwrap_or(board);
            pins(http, &v, url, name).await
        }
        Some(Pin::User(user)) => {
            let v = widget(http, &format!("users/{user}/pins/")).await
                .map_err(|_| "Could not read that profile. Try one of its boards instead.".to_string())?;
            pins(http, &v, url, format!("@{user}")).await
        }
        None => Err("Paste a pin, a board or a profile. Pinterest searches cannot be read.".into()),
    }
}

async fn pins(http: &Client, v: &Value, url: &Url, name: String) -> Result<Resolved, String> {
    let list = v["data"]["pins"].as_array().cloned().unwrap_or_default();
    let mut items = vec![];
    // Video pins need their own page (1-2 MB each), so go a few at a time.
    for batch in list.chunks(6) {
        let jobs = batch.iter().map(|p| {
            let src = format!("https://www.pinterest.com/pin/{}/", p["id"].as_str().unwrap_or(""));
            async move { pin_from_json(http, p, &src).await }
        });
        items.extend(futures_util::future::join_all(jobs).await.into_iter().flatten());
    }
    if items.is_empty() {
        return Err("That board has no public pins.".into());
    }
    let mut clean = url.clone();
    clean.set_query(None);
    clean.set_fragment(None);
    Ok(Resolved { items, feed: Some((clean.to_string(), name)) })
}

async fn pin_from_json(http: &Client, p: &Value, src: &str) -> Option<Found> {
    let img = ["564x", "237x", "236x"].iter().find_map(|s| p["images"][s]["url"].as_str())?;
    let mut f = pinimg(src, img);
    let dim = |k: &str| p["images"]["564x"][k].as_u64().unwrap_or(0) as u32;
    (f.width, f.height) = (dim("width"), dim("height"));
    let desc = unescape(p["description"].as_str().unwrap_or("").trim());
    f.title = desc.chars().take(120).collect();
    f.credit = unescape(p["pinner"]["full_name"].as_str().unwrap_or(""));
    if p["is_video"] == true || !p["story_pin_data"].is_null() {
        // If the clip cannot be found, its cover picture is still worth having.
        match pin_clip(http, src).await {
            Some(Clip::Mp4(url)) => (f.kind, f.media, f.fallback) = (Kind::Video, url, None),
            Some(Clip::Youtube(id)) => (f.kind, f.media, f.fallback) = (Kind::Youtube, id, None),
            None => {}
        }
    } else if let (Some("gif"), Some(gif)) = (p["embed"]["type"].as_str(), p["embed"]["src"].as_str()) {
        f.fallback = Some(f.media);
        f.media = gif.into();
    }
    Some(f)
}

#[derive(Debug, PartialEq)]
enum Clip {
    Mp4(String),
    Youtube(String),
}

async fn pin_clip(http: &Client, pin_url: &str) -> Option<Clip> {
    let page = text(get(http, pin_url).await.ok()?).await.ok()?;
    for c in clip_candidates(&page) {
        match &c {
            Clip::Youtube(_) => return Some(c),
            Clip::Mp4(u) if http.head(u).send().await.is_ok_and(|r| r.status().is_success()) => return Some(c),
            _ => {}
        }
    }
    None
}

/// The page's structured data names this pin's own clip; other clips on the
/// page are recommendations. MP4 versions sit at predictable paths.
fn clip_candidates(page: &str) -> Vec<Clip> {
    static HASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"/videos/[^"\\]*?/((?:[0-9a-f]{2}/){3}[0-9a-f]{32})"#).unwrap());
    static MP4: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https://v1\.pinimg\.com/[^"\\]+\.mp4"#).unwrap());
    static EMBED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""embedUrl":"([^"\\]+)"#).unwrap());
    let Some(at) = page.find(r#""VideoObject""#) else { return vec![] };
    let data = page[at..].split("</script>").next().unwrap_or("");
    if let Some(id) = EMBED.captures(data).and_then(|c| Url::parse(&c[1]).ok()).and_then(|u| youtube_id(&u)) {
        return vec![Clip::Youtube(id)];
    }
    let mut v = vec![];
    if let Some(h) = HASH.captures(data) {
        for bucket in ["mc", "iht"] {
            for (size, tail) in [("720p", ""), ("expMp4", "_t4")] {
                v.push(Clip::Mp4(format!("https://v1.pinimg.com/videos/{bucket}/{size}/{}{tail}.mp4", &h[1])));
            }
        }
    }
    // Named outright, but usually the smallest version.
    v.extend(MP4.find(data).map(|m| Clip::Mp4(m.as_str().into())));
    v
}

// ---------- Collections ----------

/// A JSON file of links, e.g. one hosted on GitHub Pages.
async fn collection(http: &Client, url: &Url) -> Result<Resolved, String> {
    let bad = || "That JSON file is not a Pasteup collection.".to_string();
    let v: Value = serde_json::from_str(&text(get(http, url.as_str()).await?).await?).map_err(|_| bad())?;
    let list = v["items"].as_array().ok_or_else(bad)?;
    let default_mode = v["mode"].as_str();
    let jobs = list.iter().take(500).filter_map(|e| {
        let link = e.as_str().or_else(|| e["url"].as_str())?.to_string();
        Some((link, e.clone()))
    });
    // One after another: a large collection must not hammer a single host.
    let mut items = vec![];
    for (link, e) in jobs {
        // Collections come from other people, so no local files or local network.
        let found = match Url::parse(&link) {
            Ok(u) if u.scheme() == "scene" => Box::pin(resolve(http, &link)).await,
            Ok(u) if public_host(&u) && ext_of(u.path()) != "json" => Box::pin(remote(http, u)).await,
            _ => continue,
        };
        match found {
            Ok(r) => {
                for mut f in r.items {
                    if let Some(t) = e["title"].as_str() {
                        f.title = t.into();
                    }
                    if let Some(t) = e["credit"].as_str() {
                        f.credit = t.into();
                    }
                    f.modes = e["mode"].as_str().or(default_mode).map(|m| vec![m.to_string()]).unwrap_or_default();
                    items.push(f);
                }
            }
            Err(why) => log::warn!("collection entry {link}: {why}"),
        }
    }
    if items.is_empty() {
        return Err("Nothing in that collection could be loaded.".into());
    }
    let name = v["name"].as_str().unwrap_or("Collection").to_string();
    Ok(Resolved { items, feed: Some((url.to_string(), name)) })
}

fn public_host(u: &Url) -> bool {
    matches!(u.scheme(), "http" | "https")
        && match u.host() {
            Some(url::Host::Domain(d)) => d.contains('.') && !d.ends_with(".local") && !d.ends_with(".localhost") && !d.ends_with(".internal"),
            Some(url::Host::Ipv4(a)) => !(a.is_loopback() || a.is_private() || a.is_link_local() || a.is_unspecified()),
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn youtube_forms() {
        for s in [
            "https://www.youtube.com/watch?v=aqz-KE-bpKQ&t=10", "https://youtu.be/aqz-KE-bpKQ?si=x",
            "https://m.youtube.com/shorts/aqz-KE-bpKQ", "https://www.youtube.com/live/aqz-KE-bpKQ",
        ] {
            assert_eq!(youtube_id(&u(s)).as_deref(), Some("aqz-KE-bpKQ"), "{s}");
        }
        assert_eq!(youtube_id(&u("https://www.youtube.com/playlist?list=PL12_a")).as_deref(), Some("playlist:PL12_a"));
        assert_eq!(youtube_id(&u("https://www.youtube.com/@Blender")), None);
        assert_eq!(youtube_id(&u("https://evil.com/watch?v=aqz-KE-bpKQ")), None);
    }

    #[test]
    fn pinterest_forms() {
        let p = |s: &str| parse_pinterest(&u(s));
        assert!(matches!(p("https://za.pinterest.com/pin/424605071136961057/"), Some(Pin::One(i)) if i == "424605071136961057"));
        assert!(matches!(p("https://www.pinterest.com/pin/some-title--4246/"), Some(Pin::One(i)) if i == "4246"));
        assert!(matches!(p("https://pinterest.com/anna/cars/"), Some(Pin::Board { board, .. }) if board == "cars"));
        assert!(matches!(p("https://pinterest.com/anna/_saved/"), Some(Pin::User(_))));
        assert!(p("https://pinterest.com/search/pins/?q=x").is_none());
    }

    #[test]
    fn pinterest_hosts() {
        assert!(is_pinterest("www.pinterest.co.uk") && is_pinterest("za.pinterest.com") && is_pinterest("pin.it"));
        assert!(!is_pinterest("notpinterest.com"));
    }

    #[test]
    fn pinimg_upgrades() {
        let f = pinimg("x", "https://i.pinimg.com/236x/dc/59/c7/a.jpg");
        assert_eq!(f.media, "https://i.pinimg.com/originals/dc/59/c7/a.jpg");
        assert_eq!(f.fallback.unwrap(), "https://i.pinimg.com/736x/dc/59/c7/a.jpg");
    }

    #[test]
    fn video_pin_ignores_recommended_clips() {
        let page = r#"https://v1.pinimg.com/videos/mc/720p/00/11/22/00112233445566778899aabbccddeeff.mp4
            <script type="application/ld+json">{"@type":"VideoObject","thumbnailUrl":"https://i.pinimg.com/videos/thumbnails/originals/91/ee/22/91ee22f657cd9bf8979623646d9b26fb.0000000.jpg"}</script>"#;
        assert_eq!(clip_candidates(page)[0], Clip::Mp4("https://v1.pinimg.com/videos/mc/720p/91/ee/22/91ee22f657cd9bf8979623646d9b26fb.mp4".into()));
        assert!(clip_candidates("<html>").is_empty());
        let yt = r#"{"@type":"VideoObject","embedUrl":"http://www.youtube.com/embed/4-GpAtiSX7o?autohide=1\u0026hd=1"}</script>"#;
        assert_eq!(clip_candidates(yt), [Clip::Youtube("4-GpAtiSX7o".into())]);
    }

    #[test]
    fn meta_any_order() {
        let page = r#"<meta content="https://a/b.jpg?x=1&amp;y=2" data-app="true" property="og:image"/><meta property='og:title' content='It&#39;s'>"#;
        assert_eq!(meta(page, "og:image").unwrap(), "https://a/b.jpg?x=1&y=2");
        assert_eq!(meta(page, "og:title").unwrap(), "It's");
    }

    #[test]
    fn splitting() {
        let v = split_links("https://a.com/1.jpg https://a.com/2.jpg\n\n<https://pin.it/x>,\nhttps://a.com/1.jpg");
        assert_eq!(v, ["https://a.com/1.jpg", "https://a.com/2.jpg", "https://pin.it/x"]);
        #[cfg(windows)]
        assert_eq!(split_links("\"C:\\My Pictures\\a b.jpg\""), ["C:\\My Pictures\\a b.jpg"]);
    }

    #[test]
    fn collections_cannot_reach_inside() {
        for s in ["http://127.0.0.1/x.jpg", "http://192.168.0.2/x.jpg", "http://localhost/x.jpg", "file:///c:/x.jpg", "http://[::1]/x.jpg"] {
            assert!(!public_host(&u(s)), "{s}");
        }
        assert!(public_host(&u("https://upload.wikimedia.org/x.jpg")));
    }

    /// Live network check: `cargo test -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn live_links() {
        let http = client();
        let (board, pin, yt, missing) = tokio::join!(
            resolve(&http, "https://www.pinterest.com/pinterest/official-news/"),
            resolve(&http, "https://za.pinterest.com/pin/424605071136961057/"),
            resolve(&http, "https://youtu.be/aqz-KE-bpKQ"),
            resolve(&http, "https://www.pinterest.com/pinterest/no-such-board-zzz/"),
        );
        let board = board.unwrap();
        assert!(board.items.len() > 20 && board.feed.is_some());
        let videos = board.items.iter().filter(|i| i.kind == Kind::Video).count();
        let gifs = board.items.iter().filter(|i| i.media.ends_with(".gif")).count();
        let tubes = board.items.iter().filter(|i| i.kind == Kind::Youtube).count();
        println!("board: {} items, {videos} videos, {tubes} youtube, {gifs} gifs", board.items.len());
        assert!(videos > 0 && gifs > 0 && tubes > 0);
        let pin = &pin.unwrap().items[0];
        assert!(pin.kind == Kind::Video && pin.media.ends_with(".mp4"), "{pin:?}");
        let yt = &yt.unwrap().items[0];
        assert!(yt.title.contains("Big Buck Bunny"), "{yt:?}");
        assert!(missing.is_err());
    }
}
