mod domain;
mod model;
mod routing;
mod store;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use futures_util::{Stream, StreamExt};
use model::*;
use serde_json::json;
use std::{
    convert::Infallible,
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};
use store::Store;
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;

#[derive(Clone)]
struct AppState {
    store: Store,
    revision: watch::Sender<u64>,
    origins: Vec<String>,
}

struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}

async fn snapshot(State(app): State<AppState>) -> Result<Json<Platform>, ApiError> {
    app.store
        .snapshot()
        .await
        .map(Json)
        .map_err(|e| ApiError(StatusCode::SERVICE_UNAVAILABLE, e))
}

async fn command(
    State(app): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<Command>, JsonRejection>,
) -> Result<Json<CommandResult>, ApiError> {
    if headers
        .get("x-platform-intent")
        .and_then(|v| v.to_str().ok())
        != Some("local-simulator")
    {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "本地模拟请求标识缺失".into(),
        ));
    }
    if let Some(origin) = headers.get("origin")
        && !app
            .origins
            .iter()
            .any(|allowed| origin.as_bytes() == allowed.as_bytes())
    {
        return Err(ApiError(StatusCode::FORBIDDEN, "请求来源不允许".into()));
    }
    let Json(command) =
        payload.map_err(|error| ApiError(error.status(), "请求 JSON 格式或字段无效".into()))?;
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|k| {
            (16..=128).contains(&k.len())
                && k.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
        .ok_or(ApiError(
            StatusCode::BAD_REQUEST,
            "需要 16–128 字符的幂等键".into(),
        ))?;
    let result = app.store.command(key, command).await.map_err(|e| {
        ApiError(
            if e.starts_with("数据库") {
                StatusCode::SERVICE_UNAVAILABLE
            } else {
                StatusCode::CONFLICT
            },
            e,
        )
    })?;
    if !result.replayed {
        app.revision.send_replace(result.revision);
    }
    Ok(Json(result))
}

async fn events(State(app): State<AppState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = WatchStream::new(app.revision.subscribe()).map(|revision| {
        Ok(Event::default()
            .event("revision")
            .id(revision.to_string())
            .data(revision.to_string()))
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or("autonomy_server=info".into()),
        )
        .init();
    if std::env::var("PLATFORM_MODE").unwrap_or("simulation".into()) != "simulation" {
        return Err(
            "Only simulation mode is implemented; live mode is intentionally blocked".into(),
        );
    }
    let url = std::env::var("DATABASE_URL")
        .unwrap_or("mysql://autonomy:local-simulator-only@127.0.0.1:13316/autonomy".into());
    let store = Store::open(&url).await?;
    let revision = store.snapshot().await?.revision;
    let (revision, _) = watch::channel(revision);
    let port: u16 = std::env::var("API_PORT").unwrap_or("8091".into()).parse()?;
    let web_port = std::env::var("WEB_PORT").unwrap_or("5178".into());
    let app = AppState {
        store,
        revision,
        origins: vec![
            format!("http://localhost:{web_port}"),
            format!("http://127.0.0.1:{web_port}"),
            format!("http://127.0.0.1:{port}"),
        ],
    };
    let worker = app.clone();
    let task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            match worker.store.tick().await {
                Ok(Some(revision)) => {
                    worker.revision.send_replace(revision);
                }
                Ok(None) => {}
                Err(error) => tracing::error!(%error,"simulator tick failed"),
            }
        }
    });
    let router = Router::new()
        .route(
            "/healthz",
            get(|| async { Json(json!({"status":"ok","mode":"simulation"})) }),
        )
        .route("/api/v1/snapshot", get(snapshot))
        .route("/api/v1/commands", post(command))
        .route("/api/v1/events", get(events))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(app);
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address,"local simulation API ready");
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    task.abort();
    Ok(())
}
