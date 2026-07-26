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
    build_tree, generate_project_id, read_file_content, scaffold_project,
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

fn ok_json(data: impl serde::Serialize) -> impl IntoResponse {
    Json(json!({ "ok": true, "data": data }))
}

fn err_json(msg: impl Into<String>) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "ok": false, "error": msg.into() })),
    )
}

fn not_found_json(msg: impl Into<String>) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "ok": false, "error": msg.into() })),
    )
}

fn internal_err_json(msg: impl Into<String>) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "ok": false, "error": msg.into() })),
    )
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
        None => return not_found_json("project not found").into_response(),
    };
    match build_tree(&path) {
        Ok(tree) => ok_json(tree).into_response(),
        Err(e) => not_found_json(e).into_response(),
    }
}

async fn get_file_content(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> impl IntoResponse {
    let path = match state.projects.get(&id) {
        Some(p) => p,
        None => return not_found_json("project not found").into_response(),
    };
    match read_file_content(&path, &query.path) {
        Ok(content) => ok_json(content).into_response(),
        Err(e) => {
            if e.contains("escapes") || e.contains("must be relative") || e.contains("absolute") {
                err_json(e).into_response()
            } else {
                not_found_json(e).into_response()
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
        Err(e) => return err_json(e).into_response(),
    };
    if let Err(e) = scaffold_project(&path) {
        return internal_err_json(e).into_response();
    }
    let tree = match build_tree(&path) {
        Ok(t) => t,
        Err(e) => return internal_err_json(e).into_response(),
    };
    let id = generate_project_id();
    state.projects.add(id.clone(), path);
    ok_json(json!({ "id": id, "tree": tree })).into_response()
}

pub async fn start_http_server(listen: &str, state: AppState) -> anyhow::Result<()> {
    let router = build_router(state);
    let listener = tokio::net::TcpListener::bind(listen).await?;
    log::info!("HTTP server listening on {}", listen);
    axum::serve(listener, router).await?;
    Ok(())
}
