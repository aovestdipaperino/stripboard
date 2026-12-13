// Rust guideline compliant 2025-10-17
//! Stripboard: a small Kanban server that AI agents update through HTTP and hooks.
//!
//! Tasks live in three columns (TO-DO, IN-PROGRESS, DONE). Agents create and
//! move them through the JSON API under `/api`, or by forwarding raw Claude Code
//! hook payloads to `/api/hooks/{agent}`. The board is served at `/`, and
//! every task has a detail dashboard at `/tasks/{id}`.

mod api;
mod hooks;
mod model;
mod store;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use mimalloc::MiMalloc;
use tracing_subscriber::EnvFilter;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// Command-line options.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Address to listen on.
    #[arg(long, env = "STRIPBOARD_ADDR", default_value = "127.0.0.1:7878")]
    addr: SocketAddr,

    /// SQLite database file; created if missing.
    #[arg(long, env = "STRIPBOARD_DB", default_value = "stripboard.db")]
    db: PathBuf,

    /// Public base URL used in task links; defaults to `http://<addr>`.
    #[arg(long, env = "STRIPBOARD_PUBLIC_URL")]
    public_url: Option<String>,

    /// Minutes of silence after which a session's in-progress cards are released; 0 disables.
    #[arg(long, env = "STRIPBOARD_STALE_AFTER", default_value_t = 30, value_name = "MINUTES")]
    stale_after: u64,

    /// Minutes a single tool call may run before its session counts as silent again; 0 disables.
    ///
    /// A session inside a tool call sends no hook until the call returns, so a
    /// long test run is busy, not gone. This bounds how long a session killed
    /// mid-call keeps its cards.
    #[arg(long, env = "STRIPBOARD_MAX_CALL", default_value_t = 120, value_name = "MINUTES")]
    max_call: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let args = Args::parse();
    let store = store::Store::open(&args.db)?;
    let base_url = args.public_url.unwrap_or_else(|| format!("http://{}", args.addr));
    let state = api::AppState::new(store, &base_url);
    if args.stale_after > 0 {
        api::spawn_watchdog(
            state.clone(),
            Duration::from_secs(args.stale_after.saturating_mul(60)),
            Duration::from_secs(args.max_call.saturating_mul(60)),
        );
    }
    let app = api::router(state);

    let listener = tokio::net::TcpListener::bind(args.addr).await.with_context(|| format!("binding {}", args.addr))?;
    tracing::info!(board = %base_url, db = %args.db.display(), "stripboard listening");
    axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await?;
    Ok(())
}

async fn shutdown_signal() {
    if let Err(e) = tokio::signal::ctrl_c().await {
        tracing::warn!(error = %e, "could not listen for ctrl-c");
        std::future::pending::<()>().await;
    }
}
