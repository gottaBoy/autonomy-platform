mod application;
mod domain;
mod infrastructure;
mod interfaces;

use application::service::PlatformService;
use infrastructure::mysql::MySqlWorkspaceRepository;
use interfaces::http::{self, AppState};
use std::{
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};
use tokio::sync::watch;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or("autonomy_server=info".into()),
        )
        .init();
    if std::env::var("PLATFORM_MODE").unwrap_or("simulation".into()) != "simulation" {
        return Err(
            "Only simulation mode is implemented; live mode is intentionally blocked".into(),
        );
    }
    let url = std::env::var("DATABASE_URL")
        .unwrap_or("mysql://autonomy:local-simulator-only@127.0.0.1:13316/autonomy".into());
    let service = PlatformService::new(MySqlWorkspaceRepository::open(&url).await?);
    let revision = service.snapshot().await?.revision;
    let (revision, _) = watch::channel(revision);
    let port: u16 = std::env::var("API_PORT").unwrap_or("8091".into()).parse()?;
    let web_port = std::env::var("WEB_PORT").unwrap_or("5178".into());
    let app = AppState {
        service,
        revision,
        origins: vec![
            format!("http://localhost:{web_port}"),
            format!("http://127.0.0.1:{web_port}"),
            format!("http://127.0.0.1:{port}"),
        ],
    };
    let worker = app.clone();
    let task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            match worker.service.tick().await {
                Ok(Some(revision)) => {
                    worker.revision.send_replace(revision);
                }
                Ok(None) => {}
                Err(error) => tracing::error!(%error,"simulator tick failed"),
            }
        }
    });
    let router = http::router(app);
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address,"local simulation API ready");
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    task.abort();
    Ok(())
}
