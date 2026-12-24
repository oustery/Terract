use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::SystemTime;

use axum::body::{Bytes, Body};
use axum::extract::DefaultBodyLimit;
use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::Json;
use axum::Router;
use serde::Deserialize;
use serde_json::json;
use tokio_util::io::ReaderStream;

use crate::bridge::SystemBridge;
use crate::files;
use crate::constant_time_eq;

const INDEX_HTML: &str = include_str!("web/index.html");

/// Shared state of the HTTP API.
#[derive(Clone)]
pub struct AppState {
    pub token: String,
    pub root: PathBuf,
    pub bridge: Arc<dyn SystemBridge>,
    pub http_port: u16,
    pub ftp_port: u16,
    pub started_at: SystemTime,
    /// Weak handle so the web UI can trigger a stop without a cycle.
    pub terract: Weak<crate::Terract>,
}

/// Runs the axum server on `addr` until the task is aborted.
pub async fn serve(state: Arc<AppState>, addr: String) {
    let app = router(state);
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("HTTP: cannot bind {addr}: {e}");
            return;
        }
    };
    tracing::info!("HTTP server listening on {addr}");
    if let Err(e) = axum::serve(listener, app).await {
        tracing::error!("HTTP server exited: {e}");
    }
}

fn router(state: Arc<AppState>) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/device", get(device_info))
        .route(
            "/files",
            get(list_files).post(upload_file).delete(delete_entry),
        )
        // `POST /api/files` is the canonical upload route; the explicit
        // `/files/upload` spelling is what the web UI and the README use.
        .route("/files/upload", post(upload_file))
        .route("/files/mkdir", post(make_dir))
        .route("/files/rename", post(rename_entry))
        .route("/files/download", get(download_file))
        .route("/clipboard", get(get_clipboard).post(set_clipboard))
        .route("/server/stop", post(stop_server))
        .layer(axum::middleware::from_fn_with_state(state.clone(), auth_middleware))
        .with_state(state);

    Router::new()
        .route("/", get(index))
        .nest("/api", api)
        .layer(DefaultBodyLimit::max(512 * 1024 * 1024))
}

/// Requires `Authorization: Bearer <token>` on every /api route.
async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    req: axum::http::Request<Body>,
    next: axum::middleware::Next,
) -> Response {
    let authorized = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")))
        .is_some_and(|t| constant_time_eq(t.trim(), &state.token));
    if authorized {
        next.run(req).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "unauthorized" })),
        )
            .into_response()
    }
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn health(State(state): State<Arc<AppState>>) -> Response {
    let uptime = state
        .started_at
        .elapsed()
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Json(json!({ "status": "ok", "uptime": uptime })).into_response()
}

async fn device_info(State(state): State<Arc<AppState>>) -> Response {
    let mut info = serde_json::to_value(state.bridge.device_info().await)
        .unwrap_or_else(|_| serde_json::Value::Object(Default::default()));
    if let Some(obj) = info.as_object_mut() {
        obj.insert("httpPort".into(), json!(state.http_port));
        obj.insert("ftpPort".into(), json!(state.ftp_port));
        obj.insert("root".into(), json!(state.root.display().to_string()));
    }
    Json(info).into_response()
}

#[derive(Deserialize)]
struct PathQuery {
    path: Option<String>,
}

#[derive(Deserialize)]
struct FromToQuery {
    from: Option<String>,
    to: Option<String>,
}

#[derive(Deserialize)]
struct ClipboardBody {
    text: Option<String>,
}

fn not_found(error: impl Into<String>) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": error.into() })),
    )
        .into_response()
}

async fn list_files(State(state): State<Arc<AppState>>, Query(q): Query<PathQuery>) -> Response {
    let rel = q.path.clone().unwrap_or_default();
    let clean = files::clean_rel(&rel);
    let root = state.root.clone();
    let result = tokio::task::spawn_blocking(move || files::list_dir(&root, &rel))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(entries) => {
            Json(json!({ "path": clean, "entries": entries })).into_response()
        }
        Err(e) => not_found(e),
    }
}

async fn upload_file(
    State(state): State<Arc<AppState>>,
    Query(q): Query<PathQuery>,
    body: Bytes,
) -> Response {
    let rel = q.path.clone().unwrap_or_default();
    let clean = files::clean_rel(&rel);
    if clean.is_empty() {
        return not_found("missing ?path= (target file path)");
    }
    let root = state.root.clone();
    let bytes = body.to_vec();
    let target = clean.clone();
    let result = tokio::task::spawn_blocking(move || {
        let full = files::resolve(&root, &target);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&full, &bytes).map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(()) => Json(json!({ "ok": true, "path": clean })).into_response(),
        Err(e) => not_found(e),
    }
}

async fn make_dir(State(state): State<Arc<AppState>>, Query(q): Query<PathQuery>) -> Response {
    let rel = q.path.clone().unwrap_or_default();
    let root = state.root.clone();
    let result = tokio::task::spawn_blocking(move || files::make_dir(&root, &rel))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => not_found(e),
    }
}

async fn delete_entry(State(state): State<Arc<AppState>>, Query(q): Query<PathQuery>) -> Response {
    let rel = q.path.clone().unwrap_or_default();
    let root = state.root.clone();
    let result = tokio::task::spawn_blocking(move || files::delete(&root, &rel))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => not_found(e),
    }
}

async fn rename_entry(State(state): State<Arc<AppState>>, Query(q): Query<FromToQuery>) -> Response {
    let from = q.from.clone().unwrap_or_default();
    let to = q.to.clone().unwrap_or_default();
    if files::clean_rel(&from).is_empty() || files::clean_rel(&to).is_empty() {
        return not_found("missing ?from= and ?to=");
    }
    let root = state.root.clone();
    let result = tokio::task::spawn_blocking(move || files::rename(&root, &from, &to))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    match result {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => not_found(e),
    }
}

async fn download_file(State(state): State<Arc<AppState>>, Query(q): Query<PathQuery>) -> Response {
    let rel = q.path.clone().unwrap_or_default();
    let root = state.root.clone();
    let opened = tokio::task::spawn_blocking(move || {
        let rel = files::clean_rel(&rel);
        if rel.is_empty() {
            return Err("missing ?path=".to_string());
        }
        let full = files::resolve(&root, &rel);
        let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
        let file = std::fs::File::open(&full).map_err(|e| e.to_string())?;
        let name = full
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "download".to_string());
        Ok((name, meta.len(), file))
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));

    match opened {
        Ok((name, len, std_file)) => {
            let stream = ReaderStream::new(tokio::fs::File::from_std(std_file));
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "application/octet-stream")
                .header(
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{}\"", name.replace('"', "")),
                )
                .header(header::CONTENT_LENGTH, len.to_string())
                .body(Body::from_stream(stream))
                .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "bad response").into_response())
        }
        Err(e) => not_found(e),
    }
}

async fn get_clipboard(State(state): State<Arc<AppState>>) -> Response {
    match state.bridge.get_clipboard().await {
        Ok(text) => Json(json!({ "text": text })).into_response(),
        Err(e) => not_found(e),
    }
}

async fn set_clipboard(State(state): State<Arc<AppState>>, body: Json<ClipboardBody>) -> Response {
    let text = body.text.clone().unwrap_or_default();
    match state.bridge.set_clipboard(&text).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => not_found(e),
    }
}

async fn stop_server(State(_state): State<Arc<AppState>>) -> Response {
    // Take the instance out of the registry so concurrent stop calls are
    // no-ops, then stop on a dedicated thread: stop() shuts the runtime down,
    // which must not happen from inside a runtime task.
    let terract = match crate::INSTANCE.lock().ok().and_then(|mut g| g.take()) {
        Some(t) => t,
        None => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "error": "not running" })),
            )
                .into_response()
        }
    };
    std::thread::spawn(move || terract.stop());
    Json(json!({ "stopping": true })).into_response()
}
