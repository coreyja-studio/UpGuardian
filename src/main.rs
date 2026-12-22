//! UpGuardian: an uptime monitor. Runs the HTTP server, the job worker and the cron
//! worker concurrently in one process.

use std::{net::SocketAddr, time::Duration};

use cja::jobs::{worker::job_worker, JobWorkerConfig};
use miette::{Context, IntoDiagnostic, Result};
use tokio::{net::TcpListener, task::JoinError};
use tokio_util::sync::CancellationToken;
use tower_cookies::CookieManagerLayer;
use tracing::info;

use crate::{jobs::Jobs, routes::routes};

mod app_state;
pub(crate) mod session;
mod setup;

mod cron;
mod jobs;
mod routes;

mod templates;

mod server_tracing;

use app_state::AppState;

fn main() -> Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .into_diagnostic()?
        .block_on(async { _main().await })
}

async fn run_axum(app_state: AppState) -> miette::Result<()> {
    let tracer = server_tracing::Tracer;
    let trace_layer = tower_http::trace::TraceLayer::new_for_http()
        .make_span_with(tracer)
        .on_response(tracer);

    let app = routes()
        .with_state(app_state)
        .layer(CookieManagerLayer::new())
        .layer(trace_layer);

    let addr = SocketAddr::from(([0, 0, 0, 0], 3001));
    let listener = TcpListener::bind(&addr).await.unwrap();
    tracing::debug!("listening on {}", addr);

    axum::serve(listener, app)
        .await
        .into_diagnostic()
        .wrap_err("Failed to run server")?;

    Ok(())
}

async fn _main() -> Result<()> {
    setup::setup_tracing()?;

    tracing::info!("Hello, world!");

    let app_state = AppState::from_env().await?;

    let shutdown_token = CancellationToken::new();

    info!("Spawning Tasks");
    let futures = vec![
        tokio::spawn(run_axum(app_state.clone())),
        tokio::spawn({
            let app_state = app_state.clone();
            let token = shutdown_token.clone();
            async move {
                job_worker(
                    app_state,
                    Jobs,
                    Duration::from_secs(5),
                    20,
                    token,
                    JobWorkerConfig::default(),
                )
                .await
                .map_err(|e| miette::miette!("{e:#}"))
            }
        }),
        tokio::spawn({
            let app_state = app_state.clone();
            let token = shutdown_token.clone();
            async move { cron::run_cron(app_state, token).await }
        }),
    ];
    info!("Tasks Spawned");

    let results = futures::future::join_all(futures).await;
    let results: Result<Vec<Result<()>>, JoinError> = results.into_iter().collect();
    results
        .into_diagnostic()?
        .into_iter()
        .collect::<Result<Vec<()>>>()?;

    info!("Main Returning");

    Ok(())
}
