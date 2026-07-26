use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use tower_http::services::ServeDir;
use tower_http::cors::CorsLayer;

use crate::projects::{
    build_tree, derive_project_id, read_file_content, save_project_to_file, scaffold_project,
    validate_and_canonicalize, ProjectStore,
};

#[derive(Clone)]
pub struct AppState {
    pub projects: Arc<ProjectStore>,
    pub pwa_path: String,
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

    let cors = CorsLayer::permissive();

    Router::new()
        .route("/projects/{id}/", get(get_project_tree))
        .route("/projects/{id}/file", get(get_file_content))
        .route("/projects", post(open_project))
        .layer(cors)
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
