use axum::Router;

use llm_router::*;
use llm_router::{
    state::client::Client,
    state::provider::{ProviderConfig, ProviderManager},
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let providers = std::fs::read_to_string("providers.json")?;
    let providers: Vec<ProviderConfig> = serde_json::from_str(&providers)?;

    let client = Client::new();

    let provider_data = ProviderManager::from_provider_configs(&client, providers).await?;

    let app_state = state::AppState::new(client, provider_data);

    let admin = admin::admin_router(app_state.clone());
    let proxy = proxy::proxy_router(app_state.clone());

    let app = Router::new()
        .nest("/admin", admin)
        .nest("/proxy/api/v1", proxy)
        .fallback(error::not_found);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await?;
    axum::serve(listener, app).await?;

    Ok(())
}
