use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use rustic_core::repofile::SnapshotFile;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::{AppState, api::ApiResult};

/// Query parameters for `GET /api/snapshots`
#[derive(Debug, Deserialize)]
pub struct SnapshotsQuery {
    /// Filter by exact hostname
    pub host: Option<String>,
    /// Filter by exact label
    pub label: Option<String>,
    /// Filter: snapshot must contain this tag
    pub tag: Option<String>,
    /// Sort key: id, time, hostname, label, files, dirs, or size (default: time).
    pub sort: Option<String>,
    /// Sort order: "asc" | "desc"  (default: "desc")
    pub order: Option<String>,
    /// Case-insensitive substring filter across ID, label, tags, and paths.
    pub q: Option<String>,
    /// Number of results (default 25, maximum 250).
    pub limit: Option<usize>,
    /// Number of matching results to skip.
    pub offset: Option<usize>,
}

/// Response envelope for `GET /api/snapshots`
#[derive(Debug, Serialize)]
pub struct SnapshotsResponse {
    pub total: usize,
    pub items: Vec<SnapshotFile>,
}

/// GET /api/snapshots
///
/// Returns a page of snapshots after filtering and sorting on the server.
pub async fn list_snapshots(
    State(repo): State<Arc<Mutex<AppState>>>,
    Query(q): Query<SnapshotsQuery>,
) -> ApiResult<SnapshotsResponse> {
    let response = super::run_repo(repo, move |repo| {
        let mut snapshots = repo.get_matching_snapshots(|sn| {
            q.host.as_ref().map_or(true, |h| &sn.hostname == h)
                && q.label.as_ref().map_or(true, |l| &sn.label == l)
                && q.tag
                    .as_ref()
                    .map_or(true, |t| sn.tags.iter().any(|tag| tag == t))
                && q.q.as_ref().is_none_or(|q| {
                    let q = q.to_lowercase();
                    sn.id.to_string().to_lowercase().contains(&q)
                        || sn.label.to_lowercase().contains(&q)
                        || sn.tags.iter().any(|tag| tag.to_lowercase().contains(&q))
                        || sn.paths.iter().any(|path| path.to_lowercase().contains(&q))
                })
        })?;

        // Sort
        match q.sort.as_deref().unwrap_or("time") {
            "hostname" => snapshots.sort_by(|a, b| a.hostname.cmp(&b.hostname)),
            "label" => snapshots.sort_by(|a, b| a.label.cmp(&b.label)),
            "id" => snapshots.sort_by(|a, b| a.id.cmp(&b.id)),
            "files" => snapshots.sort_by(|a, b| {
                a.summary
                    .as_ref()
                    .map_or(0, |s| s.total_files_processed)
                    .cmp(&b.summary.as_ref().map_or(0, |s| s.total_files_processed))
            }),
            "dirs" => snapshots.sort_by(|a, b| {
                a.summary
                    .as_ref()
                    .map_or(0, |s| s.total_dirs_processed)
                    .cmp(&b.summary.as_ref().map_or(0, |s| s.total_dirs_processed))
            }),
            "size" => snapshots.sort_by(|a, b| {
                let sa = a.summary.as_ref().map_or(0, |s| s.total_bytes_processed);
                let sb = b.summary.as_ref().map_or(0, |s| s.total_bytes_processed);
                sa.cmp(&sb)
            }),
            // default: time
            _ => snapshots.sort_by(|a, b| a.time.cmp(&b.time)),
        }

        if q.order.as_deref().unwrap_or("desc") == "desc" {
            snapshots.reverse();
        }

        let total = snapshots.len();
        let limit = q.limit.unwrap_or(25).clamp(1, 250);
        let offset = q.offset.unwrap_or(0);
        Ok(SnapshotsResponse {
            total,
            items: snapshots.into_iter().skip(offset).take(limit).collect(),
        })
    })
    .await?;
    Ok(Json(response))
}

/// GET /api/snapshots/:id
///
/// Returns the full metadata for a single snapshot identified by its (prefix) ID.
pub async fn get_snapshot(
    State(repo): State<Arc<Mutex<AppState>>>,
    Path(id): Path<String>,
) -> ApiResult<SnapshotFile> {
    let snap = super::run_repo(repo, move |repo| {
        Ok(repo.get_snapshot_from_str(&id, |_| true)?)
    })
    .await?;
    Ok(Json(snap))
}
