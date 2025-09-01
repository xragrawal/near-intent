// Off-chain Orderbook Service for NEAR Intent-based Prediction Marketplace
// Runs 24/7 to provide high-performance order matching

use axum::{
    routing::{get, post, delete},
    Router,
};
use tower_http::cors::CorsLayer;
use tracing::{info, error};
use std::sync::Arc;

use orderbook_service::{
    api::handlers::{
        submit_order, cancel_order, get_orderbook, get_market_price,
        health_check, websocket_handler
    },
    matching::MatchingEngine,
    storage::Database,
    near_client::NearClient,
    solver_integration::{SolverIntegration, api::{submit_solver_order, get_market_liquidity, get_market_price as get_solver_market_price}},
    AppState,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    tracing_subscriber::fmt::init();
    
    info!("Starting NEAR Prediction Marketplace Orderbook Service");

    // Initialize database connection
    let database = Arc::new(Database::new().await?);
    
    // Initialize NEAR client
    let near_client = Arc::new(NearClient::new().await?);
    
    // Initialize matching engine
    let matching_engine = Arc::new(MatchingEngine::new(
        database.clone(),
        near_client.clone()
    ).await?);

    // Initialize solver integration
    let solver_integration = Arc::new(SolverIntegration::new(
        near_client.clone(),
        matching_engine.clone(),
        "solver.testnet".to_string(), // In production, this would be configurable
    ));

    // Start matching engine background task
    let matching_engine_clone = matching_engine.clone();
    tokio::spawn(async move {
        if let Err(e) = matching_engine_clone.run().await {
            error!("Matching engine error: {}", e);
        }
    });

    let app_state = AppState {
        matching_engine,
        database,
        near_client,
        solver_integration,
    };

    // Build API routes
    let app = Router::new()
        .route("/health", get(health_check))
        // Regular orderbook API
        .route("/orders", post(submit_order))
        .route("/orders/:order_id", delete(cancel_order))
        .route("/orderbook/:market_id/:outcome", get(get_orderbook))
        .route("/price/:market_id/:outcome", get(get_market_price))
        .route("/ws", get(websocket_handler))
        // Solver integration API
        .route("/solver/orders", post(submit_solver_order))
        .route("/solver/liquidity/:market_id/:outcome", get(get_market_liquidity))
        .route("/solver/price/:market_id/:outcome", get(get_solver_market_price))
        .layer(CorsLayer::permissive())
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await?;
    info!("Orderbook service listening on http://0.0.0.0:8080");

    axum::serve(listener, app).await?;

    Ok(())
}