// Core types for the orderbook service

use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub order_id: Uuid,
    pub market_id: String,
    pub condition_id: String,
    pub user_account: String,      // NEAR account ID
    pub outcome: u8,               // 0=NO, 1=YES
    pub side: OrderSide,
    pub order_type: OrderType,
    pub price: u64,                // Basis points (5000 = $0.50)
    pub original_size: u128,       // Original order size
    pub remaining_size: u128,      // Unfilled amount
    pub filled_size: u128,         // Filled amount
    pub status: OrderStatus,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub solver_account: String,    // Which solver submitted this order
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OrderSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OrderType {
    Limit,    // Execute at specified price or better
    Market,   // Execute immediately at best available price
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OrderStatus {
    Pending,         // Waiting in orderbook
    PartiallyFilled, // Some fills executed
    Filled,          // Completely filled
    Cancelled,       // Cancelled by user/solver
    Expired,         // Expired due to time
    Failed,          // Settlement failed
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trade {
    pub trade_id: Uuid,
    pub market_id: String,
    pub condition_id: String,
    pub maker_order_id: Uuid,
    pub taker_order_id: Uuid,
    pub maker_account: String,
    pub taker_account: String,
    pub maker_side: OrderSide,
    pub taker_side: OrderSide,
    pub outcome: u8,
    pub price: u64,
    pub size: u128,
    pub trade_type: TradeType,
    pub executed_at: DateTime<Utc>,
    pub settlement_status: SettlementStatus,
    pub settlement_tx_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TradeType {
    DirectMatch,    // Regular orderbook match
    Minting,        // Split USDC into YES+NO
    Burning,        // Merge YES+NO into USDC
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SettlementStatus {
    Pending,        // Trade matched, awaiting settlement
    Settling,       // Settlement transaction submitted
    Settled,        // Successfully settled on-chain
    Failed,         // Settlement failed
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OrderbookSnapshot {
    pub market_id: String,
    pub outcome: u8,
    pub bids: Vec<PriceLevel>,  // Buy orders (highest price first)
    pub asks: Vec<PriceLevel>,  // Sell orders (lowest price first)
    pub last_trade_price: Option<u64>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceLevel {
    pub price: u64,
    pub size: u128,
    pub order_count: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MarketPrice {
    pub market_id: String,
    pub outcome: u8,
    pub bid: Option<u64>,       // Best buy price
    pub ask: Option<u64>,       // Best sell price
    pub mid: Option<u64>,       // Mid price (bid+ask)/2
    pub last: Option<u64>,      // Last trade price
    pub timestamp: DateTime<Utc>,
}

// API Request/Response types
#[derive(Debug, Deserialize)]
pub struct SubmitOrderRequest {
    pub market_id: String,
    pub user_account: String,
    pub solver_account: String,
    pub outcome: u8,
    pub side: OrderSide,
    pub order_type: OrderType,
    pub price: Option<u64>,     // None for market orders
    pub size: u128,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub struct SubmitOrderResponse {
    pub order_id: Uuid,
    pub status: String,
    pub message: String,
    pub matches: Vec<TradeMatch>,
}

#[derive(Debug, Serialize)]
pub struct TradeMatch {
    pub trade_id: Uuid,
    pub counterparty: String,
    pub price: u64,
    pub size: u128,
    pub settlement_pending: bool,
}

#[derive(Debug, Deserialize)]
pub struct CancelOrderRequest {
    pub order_id: Uuid,
    pub user_account: String,
}

// WebSocket message types
#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub enum WebSocketMessage {
    OrderbookUpdate {
        market_id: String,
        outcome: u8,
        snapshot: OrderbookSnapshot,
    },
    TradeExecuted {
        trade: Trade,
    },
    OrderUpdate {
        order_id: Uuid,
        status: OrderStatus,
        filled_size: u128,
    },
}

// Settlement batch for efficient on-chain execution
#[derive(Debug, Clone)]
pub struct SettlementBatch {
    pub batch_id: Uuid,
    pub trades: Vec<Trade>,
    pub total_gas_estimate: u64,
    pub created_at: DateTime<Utc>,
}