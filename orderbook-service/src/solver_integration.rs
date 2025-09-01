// Integration with NEAR Solver Contract for Polymarket-style workflow
// User -> Solver -> Orderbook -> Settlement via CTF

use std::sync::Arc;
use anyhow::Result;
use serde_json::json;
use tracing::{info, error};
use uuid::Uuid;
use chrono::Utc;

use crate::types::{Order, OrderSide, OrderType, OrderStatus, Trade, TradeType};
use crate::matching::MatchingEngine;
use crate::near_client::NearClient;

// NEAR contract call structures matching the solver contract
#[derive(serde::Deserialize, serde::Serialize, Clone)]
pub struct SolverOrder {
    pub order_id: String,
    pub intent_id: String,
    pub user: String,
    pub market_id: String,
    pub condition_id: String,
    pub outcome: u8,
    pub side: SolverOrderSide,
    pub order_type: SolverOrderType,
    pub price: u64,
    pub amount: String, // U128 as string
    pub filled_amount: String,
    pub status: SolverOrderStatus,
    pub created_at: u64,
    pub expires_at: u64,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub enum SolverOrderSide {
    Buy,
    Sell,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub enum SolverOrderType {
    Market,
    Limit,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub enum SolverOrderStatus {
    Pending,
    PartiallyFilled,
    Filled,
    Cancelled,
    Expired,
}

#[derive(serde::Deserialize, serde::Serialize, Clone)]
pub struct TradeExecutionRequest {
    pub trade_id: String,
    pub maker_order_id: String,
    pub taker_order_id: String,
    pub market_id: String,
    pub condition_id: String,
    pub outcome: u8,
    pub price: u64,
    pub amount: String, // U128 as string
    pub trade_type: SolverTradeType,
    pub maker: String,
    pub taker: String,
    pub executed_at: u64,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub enum SolverTradeType {
    DirectMatch,
    Minting,
    Burning,
}

pub struct SolverIntegration {
    near_client: Arc<NearClient>,
    matching_engine: Arc<MatchingEngine>,
    solver_contract_id: String,
}

impl SolverIntegration {
    pub fn new(
        near_client: Arc<NearClient>,
        matching_engine: Arc<MatchingEngine>,
        solver_contract_id: String,
    ) -> Self {
        Self {
            near_client,
            matching_engine,
            solver_contract_id,
        }
    }

    /// Convert incoming solver order to orderbook order format
    pub async fn process_solver_order(&self, solver_order: SolverOrder) -> Result<Vec<Trade>> {
        info!("Processing solver order: {}", solver_order.order_id);

        // Convert solver order format to orderbook order format
        let order = Order {
            order_id: Uuid::parse_str(&solver_order.order_id).unwrap_or_else(|_| Uuid::new_v4()),
            market_id: solver_order.market_id.clone(),
            condition_id: solver_order.condition_id.clone(),
            user_account: solver_order.user.clone(),
            outcome: solver_order.outcome,
            side: match solver_order.side {
                SolverOrderSide::Buy => OrderSide::Buy,
                SolverOrderSide::Sell => OrderSide::Sell,
            },
            order_type: match solver_order.order_type {
                SolverOrderType::Market => OrderType::Market,
                SolverOrderType::Limit => OrderType::Limit,
            },
            price: solver_order.price,
            original_size: solver_order.amount.parse::<u128>()?,
            remaining_size: solver_order.amount.parse::<u128>()?,
            filled_size: solver_order.filled_amount.parse::<u128>()?,
            status: match solver_order.status {
                SolverOrderStatus::Pending => OrderStatus::Pending,
                SolverOrderStatus::PartiallyFilled => OrderStatus::PartiallyFilled,
                SolverOrderStatus::Filled => OrderStatus::Filled,
                SolverOrderStatus::Cancelled => OrderStatus::Cancelled,
                SolverOrderStatus::Expired => OrderStatus::Expired,
            },
            created_at: Utc::now(), // Use current time since we're processing now
            expires_at: if solver_order.expires_at > 0 {
                Some(Utc::now() + chrono::Duration::nanoseconds(solver_order.expires_at as i64))
            } else {
                None
            },
            solver_account: self.solver_contract_id.clone(),
        };

        // Submit to matching engine
        let trades = self.matching_engine.submit_order(order).await?;

        // For each trade generated, settle it via the solver contract
        for trade in &trades {
            if let Err(e) = self.settle_trade_via_solver(trade).await {
                error!("Failed to settle trade {} via solver: {}", trade.trade_id, e);
            }
        }

        info!("Processed solver order {} -> {} trades", solver_order.order_id, trades.len());
        Ok(trades)
    }

    /// Send trade back to solver contract for settlement via CTF
    async fn settle_trade_via_solver(&self, trade: &Trade) -> Result<()> {
        let trade_execution = TradeExecutionRequest {
            trade_id: trade.trade_id.to_string(),
            maker_order_id: trade.maker_order_id.to_string(),
            taker_order_id: trade.taker_order_id.to_string(),
            market_id: trade.market_id.clone(),
            condition_id: trade.condition_id.clone(),
            outcome: trade.outcome,
            price: trade.price,
            amount: trade.size.to_string(),
            trade_type: match trade.trade_type {
                TradeType::DirectMatch => SolverTradeType::DirectMatch,
                TradeType::Minting => SolverTradeType::Minting,
                TradeType::Burning => SolverTradeType::Burning,
            },
            maker: trade.maker_account.clone(),
            taker: trade.taker_account.clone(),
            executed_at: trade.executed_at.timestamp() as u64,
        };

        // Create orderbook signature (in production this would be cryptographically signed)
        let orderbook_signature = format!("orderbook_v1_{}", trade.trade_id);

        // Call solver contract's execute_trade method
        let args = json!({
            "trade": trade_execution,
            "orderbook_signature": orderbook_signature
        });

        info!(
            "Settling trade {} via solver contract: {} {} @ {} bps",
            trade.trade_id, trade.size, 
            if matches!(trade_execution.trade_type, SolverTradeType::DirectMatch) { "DIRECT" }
            else if matches!(trade_execution.trade_type, SolverTradeType::Minting) { "MINT" }
            else { "BURN" },
            trade.price
        );

        // In production, this would be a real NEAR contract call
        // Call solver contract via NEAR CLI
        let tx_hash = self.near_client
            .call_near_contract(
                &self.solver_contract_id,
                "execute_trade", 
                &args.to_string(),
                "200000000000000", // 200 TGas for complex trade execution
                "0" // No deposit needed
            )
            .await?;

        info!("Trade {} settlement submitted to solver: {}", trade.trade_id, tx_hash);
        Ok(())
    }

    /// Process multiple solver orders in batch (useful for intent batching)
    pub async fn process_solver_orders_batch(&self, orders: Vec<SolverOrder>) -> Result<Vec<Trade>> {
        let mut all_trades = Vec::new();

        for order in orders {
            match self.process_solver_order(order).await {
                Ok(trades) => all_trades.extend(trades),
                Err(e) => {
                    error!("Failed to process solver order: {}", e);
                    // Continue processing other orders even if one fails
                }
            }
        }

        info!("Batch processed {} solver orders -> {} total trades", 
              all_trades.len(), all_trades.len());

        Ok(all_trades)
    }

    /// Get orderbook snapshot for a specific market (used by solver for price discovery)
    pub async fn get_market_liquidity(&self, market_id: &str, outcome: u8) -> Result<serde_json::Value> {
        let snapshot = self.matching_engine
            .get_orderbook_snapshot(market_id, outcome)
            .await?;

        if let Some(snapshot) = snapshot {
            Ok(json!({
                "market_id": snapshot.market_id,
                "outcome": snapshot.outcome,
                "bids": snapshot.bids.iter().map(|level| json!({
                    "price": level.price.to_string(),
                    "size": level.size.to_string(),
                    "orders": level.order_count
                })).collect::<Vec<_>>(),
                "asks": snapshot.asks.iter().map(|level| json!({
                    "price": level.price.to_string(),
                    "size": level.size.to_string(),
                    "orders": level.order_count
                })).collect::<Vec<_>>(),
                "last_price": snapshot.last_trade_price,
                "timestamp": snapshot.timestamp
            }))
        } else {
            Ok(json!({
                "market_id": market_id,
                "outcome": outcome,
                "bids": [],
                "asks": [],
                "last_price": null,
                "timestamp": Utc::now()
            }))
        }
    }

    /// Get current market price for solver's price calculations
    pub async fn get_market_price(&self, market_id: &str, outcome: u8) -> Result<Option<u64>> {
        let price_info = self.matching_engine
            .get_market_price(market_id, outcome)
            .await?;

        if let Some(price_info) = price_info {
            // Return mid-price if available, otherwise best bid or ask
            Ok(price_info.mid.or(price_info.bid).or(price_info.ask))
        } else {
            Ok(None)
        }
    }
}

/// HTTP API endpoints for solver integration
pub mod api {
    use super::*;
    use axum::{
        extract::{Path, State},
        http::StatusCode,
        response::Json,
    };
    use crate::AppState;

    // Submit order from solver contract
    pub async fn submit_solver_order(
        State(app_state): State<AppState>,
        Json(order): Json<SolverOrder>,
    ) -> Result<Json<serde_json::Value>, StatusCode> {
        match app_state.solver_integration.process_solver_order(order).await {
            Ok(trades) => Ok(Json(json!({
                "success": true,
                "trades_generated": trades.len(),
                "trades": trades.iter().map(|t| json!({
                    "trade_id": t.trade_id,
                    "price": t.price,
                    "size": t.size,
                    "maker": t.maker_account,
                    "taker": t.taker_account
                })).collect::<Vec<_>>()
            }))),
            Err(e) => {
                error!("Failed to process solver order: {}", e);
                Err(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }

    // Get market liquidity for solver
    pub async fn get_market_liquidity(
        State(app_state): State<AppState>,
        Path((market_id, outcome)): Path<(String, u8)>,
    ) -> Result<Json<serde_json::Value>, StatusCode> {
        match app_state.solver_integration.get_market_liquidity(&market_id, outcome).await {
            Ok(liquidity) => Ok(Json(liquidity)),
            Err(e) => {
                error!("Failed to get market liquidity: {}", e);
                Err(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }

    // Get current market price for solver
    pub async fn get_market_price(
        State(app_state): State<AppState>,
        Path((market_id, outcome)): Path<(String, u8)>,
    ) -> Result<Json<serde_json::Value>, StatusCode> {
        match app_state.solver_integration.get_market_price(&market_id, outcome).await {
            Ok(price) => Ok(Json(json!({
                "market_id": market_id,
                "outcome": outcome,
                "price": price,
                "timestamp": Utc::now()
            }))),
            Err(e) => {
                error!("Failed to get market price: {}", e);
                Err(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}