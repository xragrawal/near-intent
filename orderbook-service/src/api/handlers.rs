// HTTP API handlers

use axum::{
    extract::{Path, State, WebSocketUpgrade, ws::WebSocket},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use uuid::Uuid;
use chrono::Utc;
use tracing::{info, error};

use crate::types::{
    Order, SubmitOrderRequest, SubmitOrderResponse, CancelOrderRequest, TradeMatch, OrderStatus
};
use crate::AppState;

pub async fn health_check() -> impl IntoResponse {
    Json(json!({
        "status": "healthy",
        "service": "orderbook",
        "timestamp": Utc::now()
    }))
}

pub async fn submit_order(
    State(state): State<AppState>,
    Json(request): Json<SubmitOrderRequest>,
) -> impl IntoResponse {
    info!("Received order submission: {:?}", request);

    // Validate request
    if let Err(e) = validate_order_request(&request) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": e,
                "order_id": null
            }))
        ).into_response();
    }

    // Get market info to validate and get condition_id
    let condition_id = match state.near_client.get_market_condition_id(&request.market_id).await {
        Ok(Some(id)) => id,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "error": "Market not found",
                    "order_id": null
                }))
            ).into_response();
        }
        Err(e) => {
            error!("Failed to get market info: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": "Failed to validate market",
                    "order_id": null
                }))
            ).into_response();
        }
    };

    // Create order
    let order_id = Uuid::new_v4();
    let user_account = request.user_account.clone();
    let order = Order {
        order_id,
        market_id: request.market_id,
        condition_id,
        user_account: request.user_account,
        outcome: request.outcome,
        side: request.side,
        order_type: request.order_type,
        price: request.price.unwrap_or(0), // Market orders use 0, will be filled at market price
        original_size: request.size,
        remaining_size: request.size,
        filled_size: 0,
        status: OrderStatus::Pending,
        created_at: Utc::now(),
        expires_at: request.expires_at,
        solver_account: request.solver_account,
    };

    // Submit to matching engine
    match state.matching_engine.submit_order(order).await {
        Ok(trades) => {
            let matches: Vec<TradeMatch> = trades.iter().map(|trade| {
                let counterparty = if trade.maker_account == user_account {
                    &trade.taker_account
                } else {
                    &trade.maker_account
                };

                TradeMatch {
                    trade_id: trade.trade_id,
                    counterparty: counterparty.clone(),
                    price: trade.price,
                    size: trade.size,
                    settlement_pending: true,
                }
            }).collect();

            let response = SubmitOrderResponse {
                order_id,
                status: if matches.is_empty() { "pending".to_string() } else { "partially_filled".to_string() },
                message: format!("Order submitted successfully with {} matches", matches.len()),
                matches,
            };

            info!("Order {} submitted successfully with {} matches", order_id, trades.len());

            (StatusCode::OK, Json(response)).into_response()
        }
        Err(e) => {
            error!("Failed to submit order: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": format!("Failed to submit order: {}", e),
                    "order_id": order_id
                }))
            ).into_response()
        }
    }
}

pub async fn cancel_order(
    State(state): State<AppState>,
    Path(order_id): Path<Uuid>,
    Json(request): Json<CancelOrderRequest>,
) -> impl IntoResponse {
    info!("Cancelling order: {}", order_id);

    // Verify order_id matches
    if request.order_id != order_id {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "Order ID mismatch",
                "cancelled": false
            }))
        ).into_response();
    }

    match state.matching_engine.cancel_order(order_id, &request.user_account).await {
        Ok(cancelled) => {
            if cancelled {
                info!("Order {} cancelled successfully", order_id);
                (StatusCode::OK, Json(json!({
                    "message": "Order cancelled successfully",
                    "cancelled": true
                }))).into_response()
            } else {
                (StatusCode::BAD_REQUEST, Json(json!({
                    "error": "Order could not be cancelled",
                    "cancelled": false
                }))).into_response()
            }
        }
        Err(e) => {
            error!("Failed to cancel order {}: {}", order_id, e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": format!("Failed to cancel order: {}", e),
                    "cancelled": false
                }))
            ).into_response()
        }
    }
}

pub async fn get_orderbook(
    State(state): State<AppState>,
    Path((market_id, outcome)): Path<(String, u8)>,
) -> impl IntoResponse {
    match state.matching_engine.get_orderbook_snapshot(&market_id, outcome).await {
        Ok(Some(snapshot)) => {
            (StatusCode::OK, Json(snapshot)).into_response()
        }
        Ok(None) => {
            (StatusCode::NOT_FOUND, Json(json!({
                "error": "Orderbook not found"
            }))).into_response()
        }
        Err(e) => {
            error!("Failed to get orderbook snapshot: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": format!("Failed to get orderbook: {}", e)
                }))
            ).into_response()
        }
    }
}

pub async fn get_market_price(
    State(state): State<AppState>,
    Path((market_id, outcome)): Path<(String, u8)>,
) -> impl IntoResponse {
    match state.matching_engine.get_market_price(&market_id, outcome).await {
        Ok(Some(price)) => {
            (StatusCode::OK, Json(price)).into_response()
        }
        Ok(None) => {
            (StatusCode::NOT_FOUND, Json(json!({
                "error": "Market not found"
            }))).into_response()
        }
        Err(e) => {
            error!("Failed to get market price: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": format!("Failed to get market price: {}", e)
                }))
            ).into_response()
        }
    }
}

pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> Response {
    ws.on_upgrade(|socket| websocket_connection(socket, state))
}

async fn websocket_connection(socket: WebSocket, state: AppState) {
    info!("WebSocket connection established");
    
    // TODO: Implement real-time orderbook updates
    // - Subscribe to orderbook changes
    // - Send trade notifications
    // - Send order status updates
    
    // For now, just keep the connection alive
    let (mut sender, mut receiver) = socket.split();
    
    loop {
        tokio::select! {
            msg = receiver.next() => {
                if msg.is_none() {
                    break;
                }
            }
            _ = tokio::time::sleep(tokio::time::Duration::from_secs(30)) => {
                // Send periodic ping
                if sender.send(axum::extract::ws::Message::Ping(vec![])).await.is_err() {
                    break;
                }
            }
        }
    }
    
    info!("WebSocket connection closed");
}

fn validate_order_request(request: &SubmitOrderRequest) -> Result<(), String> {
    if request.market_id.is_empty() {
        return Err("Market ID cannot be empty".to_string());
    }
    
    if request.user_account.is_empty() {
        return Err("User account cannot be empty".to_string());
    }
    
    if request.solver_account.is_empty() {
        return Err("Solver account cannot be empty".to_string());
    }
    
    if request.outcome > 1 {
        return Err("Outcome must be 0 (NO) or 1 (YES)".to_string());
    }
    
    if request.size == 0 {
        return Err("Order size must be greater than 0".to_string());
    }
    
    // Validate price for limit orders
    if matches!(request.order_type, crate::types::OrderType::Limit) {
        if let Some(price) = request.price {
            if price == 0 || price > 10000 {
                return Err("Price must be between 1 and 10000 basis points".to_string());
            }
        } else {
            return Err("Limit orders must specify a price".to_string());
        }
    }
    
    Ok(())
}