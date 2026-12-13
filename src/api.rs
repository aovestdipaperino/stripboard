// Rust guideline compliant 2025-10-17
//! HTTP routes: the JSON API used by agents, the hook endpoint, and the web UI.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{Stream, StreamExt};
use serde_json::json;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

use crate::hooks::{self, HookAction, HookPayload};
use crate::model::{DeleteTasks, Event, NewEvent, NewTask, Status, Task, TaskDetail, TaskFilter, TaskId, TaskPatch};
use crate::store::Store;

const BOARD_HTML: &str = include_str!("../assets/board.html");
const TASK_HTML: &str = include_str!("../assets/task.html");
const APP_CSS: &str = include_str!("../assets/app.css");
const APP_JS: &str = include_str!("../assets/app.js");
const LOGO_SVG: &str = include_str!("../assets/logo.svg");

/// Shared state handed to every request handler.
#[derive(Debug, Clone)]
pub struct AppState {
    store: Arc<Store>,
    base_url: Arc<str>,
    changes: broadcast::Sender<()>,
}

impl AppState {
    /// Creates state over `store`; `base_url` (no trailing slash) prefixes task links.
    #[must_use]
    pub fn new(store: Store, base_url: &str) -> Self {
        let (changes, _) = broadcast::channel(64);
        Self { store: Arc::new(store), base_url: base_url.trim_end_matches('/').into(), changes }
    }

    fn with_url(&self, mut task: Task) -> Task {
        task.url = Some(format!("{}/tasks/{}", self.base_url, task.id));
        task
    }

    fn notify(&self) {
        // No subscribers is fine: nobody has the board open.
        let _ = self.changes.send(());
    }

    /// Runs a blocking store operation off the async executor.
    async fn run<T, F>(&self, op: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Store) -> anyhow::Result<T> + Send + 'static,
    {
        let store = Arc::clone(&self.store);
        tokio::task::spawn_blocking(move || op(&store))
            .await
            .map_err(|e| ApiError::Internal(e.into()))?
            .map_err(ApiError::Internal)
    }
}

/// How often the watchdog sweeps the board for silent sessions.
const WATCHDOG_INTERVAL: Duration = Duration::from_secs(60);

/// Starts the watchdog that releases cards of sessions silent for `stale_after`.
///
/// Sessions that never send `Stop` (killed processes, headless `claude -p` runs)
/// would otherwise leave their cards in progress forever. A session inside a
/// tool call open for less than `max_call` is not silent. See
/// [`Store::release_stale`] for what a release does.
pub fn spawn_watchdog(state: AppState, stale_after: Duration, max_call: Duration) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(WATCHDOG_INTERVAL);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            match state.run(move |s| s.release_stale(stale_after, max_call, chrono::Utc::now())).await {
                Ok(0) => {}
                Ok(released) => {
                    tracing::info!(released, "watchdog released stale session cards");
                    state.notify();
                }
                Err(e) => tracing::warn!(error = ?e, "watchdog sweep failed"),
            }
        }
    })
}

/// Builds the application router.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(|| async { Html(BOARD_HTML) }))
        .route("/tasks/{id}", get(|| async { Html(TASK_HTML) }))
        .route("/app.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], APP_CSS) }))
        .route("/app.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], APP_JS) }))
        .route("/logo.svg", get(|| async { ([(header::CONTENT_TYPE, "image/svg+xml")], LOGO_SVG) }))
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/tasks", get(list_tasks).post(create_task))
        .route("/api/tasks/delete", post(delete_tasks))
        .route("/api/tasks/{id}", get(get_task).patch(update_task).delete(delete_task))
        .route("/api/tasks/{id}/events", post(add_event))
        .route("/api/hooks/{agent}", post(agent_hook))
        .route("/api/stream", get(stream))
        .with_state(state)
}

/// JSON request body whose rejections are rendered as [`ApiError`].
#[derive(FromRequest)]
#[from_request(via(Json), rejection(ApiError))]
struct JsonBody<T>(T);

/// Query string whose rejections are rendered as [`ApiError`].
#[derive(FromRequestParts)]
#[from_request(via(Query), rejection(ApiError))]
struct QueryParams<T>(T);

/// Error returned by handlers, rendered as `{"error": "..."}`.
#[derive(Debug)]
enum ApiError {
    NotFound,
    BadRequest(String),
    Internal(anyhow::Error),
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        Self::BadRequest(rejection.body_text())
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::BadRequest(rejection.body_text())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::NotFound => (StatusCode::NOT_FOUND, "task not found".to_owned()),
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::Internal(e) => {
                tracing::error!(error = ?e, "request failed");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error".to_owned())
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

async fn list_tasks(
    State(state): State<AppState>,
    QueryParams(filter): QueryParams<TaskFilter>,
) -> Result<Json<Vec<Task>>, ApiError> {
    let tasks = state.run(move |s| s.list(&filter)).await?;
    Ok(Json(tasks.into_iter().map(|t| state.with_url(t)).collect()))
}

async fn create_task(
    State(state): State<AppState>,
    JsonBody(mut new): JsonBody<NewTask>,
) -> Result<Response, ApiError> {
    new.title = new.title.trim().to_owned();
    if new.title.is_empty() {
        return Err(ApiError::BadRequest("title must not be empty".to_owned()));
    }
    let up = state.run(move |s| s.upsert(&new)).await?;
    state.notify();
    let code = if up.created { StatusCode::CREATED } else { StatusCode::OK };
    Ok((code, Json(state.with_url(up.task))).into_response())
}

async fn get_task(State(state): State<AppState>, Path(id): Path<TaskId>) -> Result<Json<TaskDetail>, ApiError> {
    let mut detail = state.run(move |s| s.detail(id)).await?.ok_or(ApiError::NotFound)?;
    detail.task = state.with_url(detail.task);
    Ok(Json(detail))
}

async fn update_task(
    State(state): State<AppState>,
    Path(id): Path<TaskId>,
    JsonBody(patch): JsonBody<TaskPatch>,
) -> Result<Json<Task>, ApiError> {
    if patch.title.as_deref().is_some_and(|t| t.trim().is_empty()) {
        return Err(ApiError::BadRequest("title must not be empty".to_owned()));
    }
    let task = state.run(move |s| s.update(id, &patch)).await?.ok_or(ApiError::NotFound)?;
    state.notify();
    Ok(Json(state.with_url(task)))
}

async fn delete_task(State(state): State<AppState>, Path(id): Path<TaskId>) -> Result<StatusCode, ApiError> {
    if !state.run(move |s| s.delete(id)).await? {
        return Err(ApiError::NotFound);
    }
    state.notify();
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes the listed tasks in one transaction; used by the board's "Clear done".
async fn delete_tasks(
    State(state): State<AppState>,
    JsonBody(req): JsonBody<DeleteTasks>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let deleted = state.run(move |s| s.delete_many(&req.ids)).await?;
    if deleted > 0 {
        state.notify();
    }
    Ok(Json(json!({ "deleted": deleted })))
}

async fn add_event(
    State(state): State<AppState>,
    Path(id): Path<TaskId>,
    JsonBody(event): JsonBody<NewEvent>,
) -> Result<(StatusCode, Json<Event>), ApiError> {
    if event.message.trim().is_empty() {
        return Err(ApiError::BadRequest("message must not be empty".to_owned()));
    }
    let event = state.run(move |s| s.add_event(id, &event)).await?.ok_or(ApiError::NotFound)?;
    state.notify();
    Ok((StatusCode::CREATED, Json(event)))
}

/// Maximum length of the agent name taken from the hook URL.
const AGENT_NAME_LIMIT: usize = 64;

/// Accepts a raw Claude Code-style hook payload (the hook's stdin) sent on behalf
/// of the agent named in the path, e.g. `/api/hooks/claude-code`, and applies it.
async fn agent_hook(
    State(state): State<AppState>,
    Path(agent): Path<String>,
    JsonBody(payload): JsonBody<HookPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let agent = agent.trim().to_owned();
    if agent.is_empty() || agent.chars().count() > AGENT_NAME_LIMIT {
        return Err(ApiError::BadRequest(format!("agent name must be 1 to {AGENT_NAME_LIMIT} characters")));
    }
    let actions = hooks::actions(&agent, &payload);
    let applied = if actions.is_empty() { 0 } else { state.run(move |s| apply_hook_actions(s, actions)).await? };
    tracing::info!(
        agent = agent.as_str(),
        event = payload.hook_event_name.as_deref().unwrap_or("-"),
        tool = payload.tool_name.as_deref().unwrap_or("-"),
        session = payload.session_id.as_deref().unwrap_or("-"),
        applied,
        "hook received"
    );
    if applied > 0 {
        state.notify();
    }
    Ok(Json(json!({ "applied": applied })))
}

fn apply_hook_actions(store: &Store, actions: Vec<HookAction>) -> anyhow::Result<usize> {
    let mut applied = 0;
    for action in actions {
        match action {
            HookAction::Upsert(new) => {
                store.upsert(&new)?;
                applied += 1;
            }
            HookAction::Patch { key, patch } => {
                if let Some(task) = store.find_by_key(&key)? {
                    store.update(task.id, &patch)?;
                    applied += 1;
                }
            }
            HookAction::Activity { agent, session_id, message } => {
                let filter = TaskFilter {
                    status: Some(Status::InProgress),
                    agent: Some(agent),
                    session_id: Some(session_id),
                    ..TaskFilter::default()
                };
                for task in store.list(&filter)? {
                    let event = NewEvent { message: message.clone(), kind: Some("tool".to_owned()) };
                    store.add_event(task.id, &event)?;
                    applied += 1;
                }
            }
            // Call records change no card, so they do not count as applied.
            HookAction::CallStarted { agent, session_id, call_id, summary } => {
                store.call_started(&agent, &session_id, &call_id, &summary)?;
            }
            HookAction::CallEnded { agent, session_id, call_id, summary, background } => {
                store.call_ended(&agent, &session_id, &call_id, &summary, background)?;
            }
            HookAction::CloseCalls { agent, session_id, include_background } => {
                store.close_calls(&agent, &session_id, include_background)?;
            }
            HookAction::FinishPrompts { agent, session_id } => {
                let prefix = hooks::prompt_key_prefix(&agent, &session_id);
                let patch = TaskPatch {
                    status: Some(Status::Done),
                    note: Some(format!("{agent} finished responding")),
                    ..TaskPatch::default()
                };
                let filter = TaskFilter {
                    status: Some(Status::InProgress),
                    agent: Some(agent),
                    session_id: Some(session_id),
                    ..TaskFilter::default()
                };
                for task in store.list(&filter)? {
                    if task.external_key.as_deref().is_some_and(|k| k.starts_with(&prefix)) {
                        store.update(task.id, &patch)?;
                        applied += 1;
                    }
                }
            }
        }
    }
    Ok(applied)
}

/// Server-sent events: emits `changed` whenever any task changes.
async fn stream(State(state): State<AppState>) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    let changes = BroadcastStream::new(state.changes.subscribe())
        .map(|_| Ok(SseEvent::default().event("changed").data("changed")));
    Sse::new(changes).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        router(AppState::new(Store::open_in_memory().unwrap(), "http://stripboard.test/"))
    }

    async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri).header("content-type", "application/json");
        let req = req.body(body.map_or_else(Body::empty, |b| Body::from(b.to_string()))).unwrap();
        let resp = app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn task_lifecycle() {
        let app = app();
        let (code, task) = call(&app, "POST", "/api/tasks", Some(json!({"title": "Do it", "agent": "bot"}))).await;
        assert_eq!(code, StatusCode::CREATED);
        assert_eq!(task["status"], "todo");
        assert_eq!(task["url"], "http://stripboard.test/tasks/1");

        let (code, task) = call(&app, "PATCH", "/api/tasks/1", Some(json!({"status": "IN-PROGRESS"}))).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(task["status"], "in_progress");

        let (code, _) = call(&app, "POST", "/api/tasks/1/events", Some(json!({"message": "halfway"}))).await;
        assert_eq!(code, StatusCode::CREATED);

        let (_, detail) = call(&app, "GET", "/api/tasks/1", None).await;
        assert_eq!(detail["events"].as_array().unwrap().len(), 3);

        let (_, list) = call(&app, "GET", "/api/tasks?status=in_progress", None).await;
        assert_eq!(list.as_array().unwrap().len(), 1);

        let (code, _) = call(&app, "DELETE", "/api/tasks/1", None).await;
        assert_eq!(code, StatusCode::NO_CONTENT);
        let (code, _) = call(&app, "GET", "/api/tasks/1", None).await;
        assert_eq!(code, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn malformed_input_yields_json_error() {
        let app = app();
        call(&app, "POST", "/api/tasks", Some(json!({"title": "t"}))).await;
        let (code, body) = call(&app, "PATCH", "/api/tasks/1", Some(json!({"status": "nope"}))).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().contains("unknown status `nope`"));
        let (code, body) = call(&app, "GET", "/api/tasks?status=nope", None).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        assert!(body["error"].is_string());
    }

    #[tokio::test]
    async fn prompt_card_collects_activity_and_finishes_on_stop() {
        let app = app();
        let hook = |body: Value| call(&app, "POST", "/api/hooks/claude-code", Some(body));
        hook(json!({"session_id": "s9", "hook_event_name": "UserPromptSubmit", "prompt": "explain main.rs"})).await;
        hook(json!({"session_id": "s9", "hook_event_name": "PostToolUse", "tool_name": "Read",
                    "tool_input": {"file_path": "src/main.rs"}}))
        .await;
        let (_, body) = hook(json!({"session_id": "s9", "hook_event_name": "Stop"})).await;
        assert_eq!(body["applied"], 1);

        let (_, detail) = call(&app, "GET", "/api/tasks/1", None).await;
        assert_eq!(detail["title"], "explain main.rs");
        assert_eq!(detail["status"], "done");
        let messages: Vec<_> = detail["events"].as_array().unwrap().iter().map(|e| e["message"].clone()).collect();
        assert!(messages.contains(&json!("Read: src/main.rs")));
    }

    #[tokio::test]
    async fn hook_path_names_the_agent_and_isolates_sessions() {
        let app = app();
        let prompt = json!({"session_id": "unknown", "hook_event_name": "UserPromptSubmit", "prompt": "same text"});
        call(&app, "POST", "/api/hooks/plank", Some(prompt.clone())).await;
        call(&app, "POST", "/api/hooks/agy", Some(prompt)).await;
        let (_, body) =
            call(&app, "POST", "/api/hooks/plank", Some(json!({"session_id": "unknown", "hook_event_name": "Stop"})))
                .await;
        assert_eq!(body["applied"], 1);

        let (_, plank) = call(&app, "GET", "/api/tasks?agent=plank", None).await;
        let (_, agy) = call(&app, "GET", "/api/tasks?agent=agy", None).await;
        assert_eq!(plank[0]["status"], "done");
        assert_eq!(agy[0]["status"], "in_progress");

        let (code, _) =
            call(&app, "POST", &format!("/api/hooks/{}", "a".repeat(65)), Some(json!({"hook_event_name": "Stop"})))
                .await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn bulk_delete_removes_listed_tasks() {
        let app = app();
        for title in ["a", "b", "c"] {
            call(&app, "POST", "/api/tasks", Some(json!({"title": title, "status": "done"}))).await;
        }
        let (code, body) = call(&app, "POST", "/api/tasks/delete", Some(json!({"ids": [1, 3, 42]}))).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(body["deleted"], 2);
        let (_, list) = call(&app, "GET", "/api/tasks", None).await;
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["title"], "b");

        let (code, _) = call(&app, "POST", "/api/tasks/delete", Some(json!({"ids": "nope"}))).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn rejects_empty_title() {
        let (code, body) = call(&app(), "POST", "/api/tasks", Some(json!({"title": "  "}))).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], "title must not be empty");
    }

    #[tokio::test]
    async fn hook_syncs_todos_and_records_activity() {
        let app = app();
        let todos = |status: &str| {
            json!({
                "session_id": "s1", "cwd": "/x/proj", "hook_event_name": "PostToolUse", "tool_name": "TodoWrite",
                "tool_input": {"todos": [{"content": "Fix bug", "status": status}]}
            })
        };
        call(&app, "POST", "/api/hooks/claude-code", Some(todos("pending"))).await;
        call(&app, "POST", "/api/hooks/claude-code", Some(todos("in_progress"))).await;
        let (_, body) = call(
            &app,
            "POST",
            "/api/hooks/claude-code",
            Some(json!({"session_id": "s1", "hook_event_name": "PostToolUse", "tool_name": "Edit",
                        "tool_input": {"file_path": "/x/proj/src/lib.rs"}})),
        )
        .await;
        assert_eq!(body["applied"], 1);

        let (_, list) = call(&app, "GET", "/api/tasks", None).await;
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 1, "same todo must not be duplicated");
        assert_eq!(list[0]["status"], "in_progress");
        assert_eq!(list[0]["project"], "proj");

        let (_, detail) = call(&app, "GET", "/api/tasks/1", None).await;
        let newest = detail["events"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(newest["kind"], "tool");
        assert_eq!(newest["message"], "Edit: /x/proj/src/lib.rs");
    }
}
