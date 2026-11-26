use std::net::SocketAddr;
use std::sync::Arc;

use axum::{Router, routing::get};
use clap::Parser;
use tokio::sync::Mutex;
use tower_http::services::ServeDir;

mod api;
mod repo;

pub use repo::AppState;

#[derive(Parser, Debug)]
#[command(
    name = "rustic-browser",
    about = "Minimal web UI for browsing rustic-rs backups"
)]
pub struct Cli {
    /// Address to listen on
    #[arg(long, default_value = "127.0.0.1:8080", env = "RUSTIC_BROWSER_ADDRESS")]
    pub address: SocketAddr,

    /// Path to the rustic repository
    #[arg(long, short = 'r', env = "RUSTIC_REPOSITORY")]
    pub repository: String,

    /// Path to a hot repository (for hot/cold setups)
    #[arg(long, env = "RUSTIC_REPO_HOT")]
    pub repository_hot: Option<String>,

    /// S3 bucket when using the OpenDAL S3 backend.
    #[arg(long, env = "RUSTIC_S3_BUCKET")]
    pub s3_bucket: Option<String>,

    /// Repository root inside the S3 bucket.
    #[arg(long, env = "RUSTIC_S3_ROOT", default_value = "/")]
    pub s3_root: String,

    /// Custom S3-compatible endpoint.
    #[arg(long, env = "RUSTIC_S3_ENDPOINT")]
    pub s3_endpoint: Option<String>,

    /// Repository password (plain text — prefer --password-file)
    #[arg(long, env = "RUSTIC_PASSWORD", hide_env_values = true)]
    pub password: Option<String>,

    /// File containing the repository password (one line)
    #[arg(long, short = 'p', env = "RUSTIC_PASSWORD_FILE")]
    pub password_file: Option<String>,

    /// Shell command whose stdout is the repository password
    #[arg(long, env = "RUSTIC_PASSWORD_COMMAND")]
    pub password_command: Option<String>,

    /// Directory to serve static frontend files from
    /// (defaults to "static" relative to the working directory)
    #[arg(long, default_value = "static")]
    pub static_dir: String,
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "rustic_browser_server=info,tower_http=info"
                    .parse()
                    .unwrap()
            }),
        )
        .init();

    let args = Cli::parse();

    tracing::info!("Opening repository: {}", args.repository);
    let state: Arc<Mutex<AppState>> = Arc::new(Mutex::new(repo::open_repo(&args)?));
    tracing::info!("Repository opened and indexed successfully");

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(serve(args, state))
}

async fn serve(args: Cli, state: Arc<Mutex<AppState>>) -> anyhow::Result<()> {
    let api_routes = Router::new()
        .route("/api/hosts", get(api::hosts::list_hosts))
        .route("/api/snapshots", get(api::snapshots::list_snapshots))
        .route("/api/snapshots/{id}", get(api::snapshots::get_snapshot))
        .route("/api/ls/{snapshot_id}", get(api::ls::ls_snapshot))
        .route(
            "/api/snapshots/{snapshot_id}/file",
            get(api::ls::download_file),
        )
        .route("/api/repoinfo", get(api::repoinfo::repo_info))
        .with_state(state);

    let static_service = ServeDir::new(&args.static_dir).append_index_html_on_directories(true);

    let app = api_routes.fallback_service(static_service);

    tracing::info!("rustic-browser listening on http://{}", args.address);
    let listener = tokio::net::TcpListener::bind(args.address).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
