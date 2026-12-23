//! A private web server on 127.0.0.1 that wallpaper pages load from.
//!
//! It exists because YouTube refuses to embed in pages without a real origin,
//! and because water effects need same-origin pictures. Every path starts with
//! a random token, so other programs and web pages cannot read the library.

use crate::{cache, config::Kind, engine::{Engine, Msg, Viewer}};
use axum::{
    body::Body,
    extract::{Path, Query, Request, State},
    http::{header, HeaderValue, StatusCode},
    response::{sse::{Event, KeepAlive, Sse}, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rust_embed::RustEmbed;
use serde::Deserialize;
use std::{convert::Infallible, sync::Arc};
use tokio::sync::broadcast::error::RecvError;
use tower::ServiceExt;
use tower_http::services::ServeFile;

#[derive(RustEmbed)]
#[folder = "../dist"]
struct Pages;

type Eng = State<Arc<Engine>>;

pub async fn start(engine: Arc<Engine>) -> std::io::Result<()> {
    // A steady port lets the wallpaper page keep its small local storage.
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", 47613)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?,
    };
    let _ = engine.port.set(listener.local_addr()?.port());
    let routes = Router::new()
        .route("/app/{*path}", get(page))
        .route("/media/{id}", get(media))
        .route("/thumb/{id}", get(thumb))
        .route("/events", get(events))
        .route("/report", post(report))
        .with_state(engine.clone());
    let app = Router::new().nest(&format!("/{}", engine.token), routes);
    tauri::async_runtime::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            log::error!("wallpaper server stopped: {e}");
        }
    });
    Ok(())
}

async fn page(Path(path): Path<String>) -> Response {
    match Pages::get(&path) {
        Some(f) => {
            let mime = mime_guess::from_path(&path).first_or_octet_stream();
            ([(header::CONTENT_TYPE, mime.as_ref().to_string()), (header::CACHE_CONTROL, "no-cache".into())], f.data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Serves with range support, which video seeking and looping need.
async fn file(path: std::path::PathBuf, req: Request) -> Response {
    let mime = cache::sniff(&path);
    match ServeFile::new(path).oneshot(req).await {
        Ok(r) => {
            let mut r = r.map(Body::new);
            r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
            r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
            r
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn media(State(e): Eng, Path(id): Path<String>, req: Request) -> Response {
    match e.media_path(&id).await {
        Ok(p) => file(p, req).await,
        Err(why) => (StatusCode::BAD_GATEWAY, why).into_response(),
    }
}

async fn thumb(State(e): Eng, Path(id): Path<String>, req: Request) -> Response {
    let Some(item) = e.item(&id) else { return StatusCode::NOT_FOUND.into_response() };
    // Prefer the small remote preview over downloading an original.
    let source = match (&item.thumb, item.kind) {
        (Some(t), _) => match e.cache.fetch(t).await {
            Ok(p) => Ok(p),
            Err(_) if item.kind == Kind::Image => e.media_path(&id).await,
            Err(why) => Err(why),
        },
        (None, Kind::Image) => e.media_path(&id).await,
        _ => return StatusCode::NO_CONTENT.into_response(),
    };
    let Ok(source) = source else { return StatusCode::BAD_GATEWAY.into_response() };
    match e.cache.thumb(&id, source).await {
        Ok(p) => file(p, req).await,
        Err(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response(),
    }
}

#[derive(Deserialize)]
struct Which {
    monitor: String,
    /// Set by the real wallpaper, not by previews in the settings window.
    wall: Option<u8>,
}

async fn events(State(e): Eng, Query(q): Query<Which>) -> impl IntoResponse {
    let stream = async_stream::stream! {
        let _here = q.wall.map(|_| Viewer::new(&e, &q.monitor));
        let mut rx = e.tx.subscribe();
        let mut last = String::new();
        loop {
            let scene = e.scene(&q.monitor).to_string();
            if scene != last {
                yield Ok::<_, Infallible>(Event::default().event("scene").data(&scene));
                last = scene;
            }
            // Wait for the next message that concerns this monitor.
            loop {
                match rx.recv().await {
                    Ok(Msg::Scene) | Err(RecvError::Lagged(_)) => break,
                    Ok(Msg::Stats(v)) => yield Ok(Event::default().event("stats").data(v.to_string())),
                    Ok(Msg::Cursor { x, y }) => {
                        if let Some(m) = e.monitors().iter().find(|m| m.key == q.monitor) {
                            let (px, py) = ((x - m.x) as f32 / m.width as f32, (y - m.y) as f32 / m.height as f32);
                            if (0.0..=1.0).contains(&px) && (0.0..=1.0).contains(&py) {
                                yield Ok(Event::default().event("cursor").data(format!("[{px:.4},{py:.4}]")));
                            }
                        }
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        }
    };
    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[derive(Deserialize)]
struct Report {
    id: String,
    error: Option<String>,
}

async fn report(State(e): Eng, Json(r): Json<Report>) -> StatusCode {
    match r.error {
        Some(why) => {
            // The server knows better than the page why a download failed.
            let why = match e.media_path(&r.id).await {
                Err(w) => w,
                Ok(_) => why,
            };
            e.report(&r.id, &why)
        }
        None => e.shown_ok(),
    }
    StatusCode::NO_CONTENT
}
