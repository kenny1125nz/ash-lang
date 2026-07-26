use std::sync::Arc;

use axum::{
    extract::{Path, Query, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use hyper_util::rt::TokioIo;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::broadcast;
use tokio_tungstenite::WebSocketStream;
use tower_http::services::ServeDir;

use crate::project_watcher::ProjectWatcherManager;
use crate::projects::{
    build_tree, derive_project_id, read_file_content, save_project_to_file, scaffold_project,
    validate_and_canonicalize, ProjectStore,
};

#[derive(Clone)]
pub struct AppState {
    pub projects: Arc<ProjectStore>,
    pub pwa_path: String,
    pub project_watcher: Arc<ProjectWatcherManager>,
}

#[derive(Deserialize)]
struct OpenProjectPayload {
    path: String,
}

#[derive(Deserialize)]
struct FileQuery {
    path: String,
}

fn err_json(code: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<serde_json::Value>) {
    (code, Json(json!({ "error": msg.into() })))
}

pub fn build_router(state: AppState) -> Router {
    let pwa_path = state.pwa_path.clone();
    let pwa_service = ServeDir::new(&pwa_path).append_index_html_on_directories(true);

    Router::new()
        .route("/projects/{id}/", get(get_project_tree))
        .route("/projects/{id}/file", get(get_file_content))
        .route("/projects/{id}/ws", get(ws_handler))
        .route("/projects", post(open_project))
        .fallback_service(pwa_service)
        .with_state(state)
}

async fn get_project_tree(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let path = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };
    match build_tree(&path) {
        Ok(tree) => Json(tree).into_response(),
        Err(e) => err_json(StatusCode::NOT_FOUND, e).into_response(),
    }
}

async fn get_file_content(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> impl IntoResponse {
    let path = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };
    match read_file_content(&path, &query.path) {
        Ok(content) => (StatusCode::OK, content).into_response(),
        Err(e) => {
            if e.contains("path traversal rejected") || e.contains("must be relative") || e.contains("not a file") {
                err_json(StatusCode::BAD_REQUEST, e).into_response()
            } else if e.contains("failed to read file") {
                err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response()
            } else {
                err_json(StatusCode::NOT_FOUND, e).into_response()
            }
        }
    }
}

async fn ws_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    req: Request,
) -> Response {
    let project_path = match state.projects.get(&id) {
        Some(p) => p,
        None => {
            return err_json(StatusCode::NOT_FOUND, "project not found").into_response();
        }
    };

    let upgrade = req.extensions().get::<hyper::upgrade::OnUpgrade>().cloned();
    let has_upgrade_headers = req.headers().get("upgrade").is_some();

    if !has_upgrade_headers || upgrade.is_none() {
        // Just acknowledge the route works
        return (StatusCode::OK, "ws route ok").into_response();
    }

    match upgrade {
        Some(on_upgrade) => {
            let pid = id.clone();
            let p_path = project_path.clone();
            let watcher = state.project_watcher.clone();
            tokio::spawn(async move {
                match on_upgrade.await {
                    Ok(upgraded) => {
                        let io = TokioIo::new(upgraded);
                        handle_ws_stream(io, pid, p_path, watcher).await;
                    }
                    Err(e) => {
                        log::error!("ws upgrade failed for {}: {}", pid, e);
                    }
                }
            });

            Response::builder()
                .status(101)
                .header("Upgrade", "websocket")
                .header("Connection", "Upgrade")
                .body(axum::body::Body::empty())
                .unwrap()
        }
        None => {
            err_json(StatusCode::BAD_REQUEST, "no upgrade future").into_response()
        }
    }
}

async fn handle_ws_stream(
    upgraded: TokioIo<hyper::upgrade::Upgraded>,
    project_id: String,
    project_path: std::path::PathBuf,
    watcher: Arc<ProjectWatcherManager>,
) {
    let ws_stream: WebSocketStream<TokioIo<hyper::upgrade::Upgraded>> =
        match tokio_tungstenite::accept_async(upgraded).await
    {
        Ok(ws) => ws,
        Err(e) => {
            log::error!("ws accept failed: {}", e);
            return;
        }
    };

    let mut rx = watcher.subscribe(project_path, &project_id);
    let (mut ws_sender, mut ws_receiver) = ws_stream.split();

    let send_task = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(msg) => {
                    if let Err(e) = ws_sender
                        .send(tokio_tungstenite::tungstenite::Message::Text(msg.into()))
                        .await
                    {
                        log::debug!("ws send error (client gone): {}", e);
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    log::debug!("ws recv lagged {} messages", n);
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    while let Some(msg) = ws_receiver.next().await {
        match msg {
            Ok(tokio_tungstenite::tungstenite::Message::Close(_)) => {
                break;
            }
            Err(e) => {
                log::debug!("ws error: {}", e);
                break;
            }
            _ => {}
        }
    }

    send_task.abort();
    watcher.unsubscribe(&project_id);
}

async fn open_project(
    State(state): State<AppState>,
    Json(payload): Json<OpenProjectPayload>,
) -> impl IntoResponse {
    let path = match validate_and_canonicalize(&payload.path) {
        Ok(p) => p,
        Err(e) => return err_json(StatusCode::BAD_REQUEST, e).into_response(),
    };
    if let Err(e) = scaffold_project(&path) {
        return err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
    }
    let tree = match build_tree(&path) {
        Ok(t) => t,
        Err(e) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    };
    let id = derive_project_id(&path);
    state.projects.add(id.clone(), path.clone());
    if let Err(e) = save_project_to_file(&id, &path) {
        log::error!("failed to persist project: {}", e);
    }
    Json(json!({ "id": id, "tree": tree })).into_response()
}

pub async fn start_http_server(listen: &str, state: AppState) -> anyhow::Result<()> {
    let router = build_router(state);
    let listener = tokio::net::TcpListener::bind(listen).await?;
    log::info!("HTTP server listening on {}", listen);
    axum::serve(listener, router).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::project_watcher::ProjectWatcherManager;
    use crate::projects::{self, ProjectStore};
    use std::sync::Arc;

    fn setup(tmp: &std::path::Path) {
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "x").unwrap();
    }

    #[tokio::test]
    async fn test_file_change_to_ws_message() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-file-change");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "updated").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        assert!(result.is_ok(), "timeout waiting for update message");
        match result.unwrap() {
            Ok(msg) => {
                let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                assert_eq!(parsed["op"], "update");
                assert_eq!(parsed["path"], ".ash/goal/f.md");
                assert_eq!(parsed["value"], "updated");
            }
            Err(e) => panic!("recv error: {:?}", e),
        }

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_create_file_sends_tree_patch() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-create");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::write(tmp.join(".ash").join("goal").join("new.md"), "new").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        assert!(result.is_ok(), "timeout waiting for tree create message");
        match result.unwrap() {
            Ok(msg) => {
                let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                assert_eq!(parsed["op"], "tree");
                assert_eq!(parsed["action"], "create");
                assert_eq!(parsed["path"], ".ash/goal/new.md");
                assert_eq!(parsed["node"]["name"], "new.md");
            }
            Err(e) => panic!("recv error: {:?}", e),
        }

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_delete_file_sends_tree_patch() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-delete");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let file = tmp.join(".ash").join("goal").join("f.md");
        let _ = std::fs::write(&file, "x");

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::remove_file(&file).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        assert!(result.is_ok(), "timeout waiting for tree delete message");
        match result.unwrap() {
            Ok(msg) => {
                let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                assert_eq!(parsed["op"], "tree");
                assert_eq!(parsed["action"], "delete");
                assert_eq!(parsed["path"], ".ash/goal/f.md");
            }
            Err(e) => panic!("recv error: {:?}", e),
        }

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_outside_project_no_message() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-outside");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        // Write to a COMPLETELY DIFFERENT directory (outside the project root)
        let outside_dir = std::env::temp_dir().join("ashd-ws-test-outside-other");
        let _ = std::fs::create_dir_all(&outside_dir);
        std::fs::write(outside_dir.join("other.md"), "outside").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;

        let result = tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv()).await;
        assert!(result.is_err(), "no message should arrive for files outside the project");

        let _ = std::fs::remove_dir_all(&outside_dir);
        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
