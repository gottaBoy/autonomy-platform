use crate::application::{
    contracts::{Command, CommandResult},
    ports::{ApplicationError, WorkspaceRepository},
    service::PlatformService,
    snapshot::Platform,
};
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
use serde_json::json;
use std::{convert::Infallible, time::Duration};
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;

#[derive(Clone)]
pub(crate) struct AppState<R: WorkspaceRepository> {
    pub service: PlatformService<R>,
    pub revision: watch::Sender<u64>,
    pub origins: Vec<String>,
}

struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}

async fn snapshot<R: WorkspaceRepository>(
    State(app): State<AppState<R>>,
) -> Result<Json<Platform>, ApiError> {
    app.service
        .snapshot()
        .await
        .map(Json)
        .map_err(|e| ApiError(StatusCode::SERVICE_UNAVAILABLE, e.to_string()))
}

async fn command<R: WorkspaceRepository>(
    State(app): State<AppState<R>>,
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
    let result = app.service.execute(key, command).await.map_err(|e| {
        ApiError(
            match e {
                ApplicationError::Infrastructure(_) | ApplicationError::InvalidSnapshot(_) => {
                    StatusCode::SERVICE_UNAVAILABLE
                }
                ApplicationError::Domain(_) | ApplicationError::IdempotencyConflict => {
                    StatusCode::CONFLICT
                }
            },
            e.to_string(),
        )
    })?;
    if !result.replayed {
        app.revision.send_replace(result.revision);
    }
    Ok(Json(result))
}

async fn events<R: WorkspaceRepository>(
    State(app): State<AppState<R>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = WatchStream::new(app.revision.subscribe()).map(|revision| {
        Ok(Event::default()
            .event("revision")
            .id(revision.to_string())
            .data(revision.to_string()))
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
}

pub(crate) fn router<R: WorkspaceRepository>(app: AppState<R>) -> Router {
    Router::new()
        .route(
            "/healthz",
            get(|| async { Json(json!({"status":"ok","mode":"simulation"})) }),
        )
        .route("/api/v1/snapshot", get(snapshot::<R>))
        .route("/api/v1/commands", post(command::<R>))
        .route("/api/v1/events", get(events::<R>))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(app)
}
