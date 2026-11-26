use std::{collections::BTreeSet, sync::Arc};

use axum::{Json, extract::State};
use tokio::sync::Mutex;

use crate::{AppState, api::ApiResult};

/// GET /api/hosts
///
/// Returns a sorted, deduplicated list of hostnames found across all snapshots.
pub async fn list_hosts(State(repo): State<Arc<Mutex<AppState>>>) -> ApiResult<Vec<String>> {
    let hosts = super::run_repo(repo, |repo| {
        let snapshots = repo.get_matching_snapshots(|_| true)?;
        let hosts: BTreeSet<String> = snapshots.into_iter().map(|sn| sn.hostname).collect();
        Ok(hosts.into_iter().collect())
    })
    .await?;
    Ok(Json(hosts))
}
