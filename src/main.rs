use std::net::IpAddr;
use std::path::PathBuf;

use anyhow::Context;
use axum::{Router, middleware};
use clap::Parser;

use llm_router::auth::AccessKeyConfig;
use llm_router::state::custom_models::CustomModelConfig;
use llm_router::state::provider::ProviderManager;
use llm_router::*;
use llm_router::{state::client::Client, state::provider::ProviderConfig};
use tower_http::cors::CorsLayer;

#[derive(Parser, Debug)]
struct Config {
    #[arg(long, default_value = "providers.json")]
    providers: PathBuf,

    #[arg(long, default_value = "keys.json")]
    keys: PathBuf,

    #[arg(long, default_value = "custom_models.json")]
    custom_models: PathBuf,

    #[arg(long, default_value = "0.0.0.0")]
    host: IpAddr,

    #[arg(short, long, default_value = "3001")]
    port: u16,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::parse();

    tracing_subscriber::fmt::init();

    let providers =
        std::fs::read_to_string(config.providers).context("failed to read providers")?;
    let providers: Vec<ProviderConfig> =
        serde_json::from_str(&providers).context("failed to parse providers")?;

    let custom_models =
        std::fs::read_to_string(config.custom_models).context("failed to read custom models")?;
    let custom_models: Vec<CustomModelConfig> =
        serde_json::from_str(&custom_models).context("failed to parse custom models")?;

    let client = Client::new()?;

    let provider_data = ProviderManager::from_configs(&client, providers, custom_models)
        .await
        .context("failed to load provider data")?;

    let keys = std::fs::read_to_string(config.keys).context("failed to read keys")?;
    let keys: Vec<AccessKeyConfig> = serde_json::from_str(&keys).context("failed to parse keys")?;

    let key_manager = keys.into_iter().collect();

    let app_state = state::AppState::new(client, provider_data, key_manager);

    let admin = admin::router(app_state.clone());
    let proxy = proxy::router(app_state.clone());

    let app = Router::new()
        .nest("/admin", admin)
        .nest("/proxy/api/v1", proxy)
        .route_layer(middleware::from_fn_with_state(
            app_state,
            auth::require_auth,
        ))
        .fallback(error::not_found)
        .layer(CorsLayer::very_permissive());

    let listener = tokio::net::TcpListener::bind((config.host, config.port)).await?;

    tracing::info!("listening on {}:{}", config.host, config.port);

    axum::serve(listener, app).await?;

    Ok(())
}
