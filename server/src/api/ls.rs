use std::{io, path::PathBuf, sync::Arc};

use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use rustic_core::{
    LsOptions,
    repofile::{Metadata, NodeType},
};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::{AppState, api::ApiResult};

/// Query parameters for `GET /api/ls/:snapshot_id`
#[derive(Debug, Deserialize)]
pub struct LsQuery {
    /// Directory path within the snapshot to list (default: "/")
    #[serde(default = "default_path")]
    pub path: String,
    /// Number of entries (default 50, maximum 500).
    pub limit: Option<usize>,
    /// Number of entries to skip.
    pub offset: Option<usize>,
    /// Case-insensitive substring filter on entry name.
    pub q: Option<String>,
    /// Sort key: name, type, size, or mtime.
    pub sort: Option<String>,
    /// Sort order: asc or desc.
    pub order: Option<String>,
}

fn default_path() -> String {
    "/".to_string()
}

/// A single entry returned by the ls endpoint.
/// `NodeType` serialises as `{"type": "file"|"dir"|"symlink"|...}` via its serde tag.
/// `Metadata` is flattened so its fields (`size`, `mtime`, `mode`, `user`, `group`, …)
/// appear at the top level alongside `path` and `type`.
#[derive(Debug, Serialize)]
pub struct LsEntry {
    /// Full path relative to the snapshot root
    pub path: PathBuf,
    #[serde(flatten)]
    pub node_type: NodeType,
    #[serde(flatten)]
    pub meta: Metadata,
}

#[derive(Debug, Serialize)]
pub struct LsResponse {
    pub total: usize,
    pub items: Vec<LsEntry>,
}

/// GET /api/ls/:snapshot_id?path=/some/dir
///
/// Lists the **direct children** of `path` within the given snapshot.
/// Non-recursive by default; directories can be drilled into by changing `path`.
pub async fn ls_snapshot(
    State(repo): State<Arc<Mutex<AppState>>>,
    Path(snapshot_id): Path<String>,
    Query(q): Query<LsQuery>,
) -> ApiResult<LsResponse> {
    let response = super::run_repo(repo, move |repo| {
        let snap = repo.get_snapshot_from_str(&snapshot_id, |_| true)?;
        let node = repo.node_from_snapshot_and_path(&snap, &q.path)?;

        // Non-recursive: only direct children of the requested path.
        let mut ls_opts = LsOptions::default();
        ls_opts.recursive = false;

        let mut entries = Vec::new();
        for item in repo.ls(&node, &ls_opts)? {
            let (path, node) = item?;
            entries.push(LsEntry {
                path: std::path::Path::new(&q.path).join(path),
                node_type: node.node_type,
                meta: node.meta,
            });
        }

        if let Some(q) = q.q.as_deref().filter(|q| !q.is_empty()) {
            let q = q.to_lowercase();
            entries.retain(|entry| {
                entry
                    .path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().to_lowercase().contains(&q))
            });
        }
        let descending = q.order.as_deref() == Some("desc");
        entries.sort_by(|a, b| {
            let a_dir = a.node_type == NodeType::Dir;
            let b_dir = b.node_type == NodeType::Dir;
            if a_dir != b_dir {
                return b_dir.cmp(&a_dir);
            }
            let order = match q.sort.as_deref().unwrap_or("name") {
                "type" => a.node_type.to_string().cmp(&b.node_type.to_string()),
                "size" => a.meta.size.cmp(&b.meta.size),
                "mtime" => a.meta.mtime.cmp(&b.meta.mtime),
                _ => a.path.cmp(&b.path),
            };
            if descending { order.reverse() } else { order }
        });

        let total = entries.len();
        let limit = q.limit.unwrap_or(50).clamp(1, 500);
        let offset = q.offset.unwrap_or(0);
        Ok(LsResponse {
            total,
            items: entries.into_iter().skip(offset).take(limit).collect(),
        })
    })
    .await?;
    Ok(Json(response))
}

/// GET /api/snapshots/:snapshot_id/file?path=/some/file
pub async fn download_file(
    State(repo): State<Arc<Mutex<AppState>>>,
    Path(snapshot_id): Path<String>,
    Query(q): Query<LsQuery>,
) -> Result<Response, crate::api::ApiError> {
    let file = super::run_repo(repo.clone(), move |repo| {
        let snapshot = repo.get_snapshot_from_str(&snapshot_id, |_| true)?;
        let node = repo.node_from_snapshot_and_path(&snapshot, &q.path)?;
        if !node.is_file() {
            return Ok(None);
        }
        let filename = node
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || ".-_ ".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();
        Ok(Some((
            repo.open_file(&node)?,
            usize::try_from(node.meta.size)?,
            filename,
        )))
    })
    .await?;
    let Some((file, size, filename)) = file else {
        return Err(crate::api::ApiError::new(anyhow::anyhow!(
            "Path is not a regular file"
        )));
    };

    let (tx, rx) = tokio::sync::mpsc::channel(2);
    tokio::spawn(async move {
        let mut file = file;
        let mut offset = 0;
        while offset < size {
            let current_offset = offset;
            let max_len = (64 * 1024).min(size - offset);
            let repo = repo.clone();
            let (next_file, chunk) = match tokio::task::spawn_blocking(move || {
                let repo = repo.blocking_lock();
                let chunk = repo.read_file_at(&file, current_offset, max_len);
                (file, chunk)
            })
            .await
            {
                Ok(result) => result,
                Err(error) => {
                    let _ = tx.send(Err(io::Error::other(error.to_string()))).await;
                    break;
                }
            };
            file = next_file;
            match chunk {
                Ok(bytes) if !bytes.is_empty() => {
                    offset += bytes.len();
                    if tx.send(Ok::<_, io::Error>(bytes)).await.is_err() {
                        break;
                    }
                }
                Ok(_) => {
                    let _ = tx
                        .send(Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "file ended before its recorded size",
                        )))
                        .await;
                    break;
                }
                Err(error) => {
                    let _ = tx.send(Err(io::Error::other(error.to_string()))).await;
                    break;
                }
            }
        }
    });

    let mut response = Response::new(Body::from_stream(
        tokio_stream::wrappers::ReceiverStream::new(rx),
    ));
    *response.status_mut() = StatusCode::OK;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    response.headers_mut().insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&size.to_string()).unwrap(),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")).unwrap(),
    );
    Ok(response)
}
