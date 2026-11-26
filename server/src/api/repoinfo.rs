use std::sync::Arc;

use axum::{Json, extract::State};
use rustic_core::repofile::ConfigFile;
use serde::Serialize;
use tokio::sync::Mutex;

use crate::{AppState, api::ApiResult};

/// Repository information returned by GET /api/repoinfo
#[derive(Debug, Serialize)]
pub struct RepoInfo {
    pub config: ConfigFile,
}

/// GET /api/repoinfo
///
/// Returns the repository configuration (id, chunker params, compression, etc.)
pub async fn repo_info(State(repo): State<Arc<Mutex<AppState>>>) -> ApiResult<RepoInfo> {
    let repo = repo.lock().await;
    Ok(Json(RepoInfo {
        config: repo.config().clone(),
    }))
}
