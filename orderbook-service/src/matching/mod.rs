// High-performance order matching engine

use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;
use anyhow::Result;
use tracing::{info, error};

use crate::types::{Order, Trade, OrderStatus, OrderType};
use crate::storage::Database;
use crate::near_client::NearClient;

pub mod engine;
pub mod settlement;

use engine::OrderBook;
use settlement::SettlementManager;

pub struct MatchingEngine {
    // Market ID -> Outcome -> OrderBook
    orderbooks: Arc<RwLock<BTreeMap<String, BTreeMap<u8, OrderBook>>>>,
    database: Arc<Database>,
    settlement_manager: Arc<SettlementManager>,
    trade_sender: mpsc::UnboundedSender<Trade>,
}

impl MatchingEngine {
    pub async fn new(
        database: Arc<Database>,
        near_client: Arc<NearClient>,
    ) -> Result<Self> {
        let settlement_manager = Arc::new(
            SettlementManager::new(database.clone(), near_client).await?
        );

        let (trade_sender, trade_receiver) = mpsc::unbounded_channel();

        // Start settlement worker
        let settlement_manager_clone = settlement_manager.clone();
        tokio::spawn(async move {
            settlement_manager_clone.run(trade_receiver).await;
        });

        Ok(Self {
            orderbooks: Arc::new(RwLock::new(BTreeMap::new())),
            database,
            settlement_manager,
            trade_sender,
        })
    }

    pub async fn submit_order(&self, order: Order) -> Result<Vec<Trade>> {
        let mut orderbooks = self.orderbooks.write().await;
        
        // Get or create orderbook for this market+outcome
        let market_orderbooks = orderbooks
            .entry(order.market_id.clone())
            .or_insert_with(BTreeMap::new);
        
        let orderbook = market_orderbooks
            .entry(order.outcome)
            .or_insert_with(OrderBook::new);

        // Store order in database
        self.database.insert_order(&order).await?;

        // Attempt to match the order
        let order_id = order.order_id;
        let order_type = order.order_type.clone();
        let trades = match order_type {
            OrderType::Market => {
                orderbook.match_market_order(order).await?
            }
            OrderType::Limit => {
                orderbook.match_limit_order(order).await?
            }
        };

        // Store trades and send for settlement
        for trade in &trades {
            self.database.insert_trade(trade).await?;
            
            if let Err(e) = self.trade_sender.send(trade.clone()) {
                error!("Failed to send trade for settlement: {}", e);
            }
        }

        info!("Order {} submitted, generated {} trades", order_id, trades.len());

        Ok(trades)
    }

    pub async fn cancel_order(&self, order_id: Uuid, user_account: &str) -> Result<bool> {
        // Acquire the write lock first to prevent race conditions with submit_order
        let mut orderbooks = self.orderbooks.write().await;
        
        // Retrieve order from database (this must be done after acquiring the lock)
        let mut order = self.database.get_order(order_id).await?
            .ok_or_else(|| anyhow::anyhow!("Order not found"))?;

        // Verify ownership
        if order.user_account != user_account {
            return Err(anyhow::anyhow!("Not authorized to cancel this order"));
        }

        // Can only cancel pending or partially filled orders
        if !matches!(order.status, OrderStatus::Pending | OrderStatus::PartiallyFilled) {
            return Err(anyhow::anyhow!("Cannot cancel order in status: {:?}", order.status));
        }

        // Remove from orderbook (within the same lock scope)
        if let Some(market_orderbooks) = orderbooks.get_mut(&order.market_id) {
            if let Some(orderbook) = market_orderbooks.get_mut(&order.outcome) {
                orderbook.remove_order(order_id).await?;
            }
        }

        // Update order status
        order.status = OrderStatus::Cancelled;
        self.database.update_order(&order).await?;

        info!("Order {} cancelled by {}", order_id, user_account);

        Ok(true)
    }

    pub async fn get_orderbook_snapshot(
        &self,
        market_id: &str,
        outcome: u8,
    ) -> Result<Option<crate::types::OrderbookSnapshot>> {
        let orderbooks = self.orderbooks.read().await;
        
        if let Some(market_orderbooks) = orderbooks.get(market_id) {
            if let Some(orderbook) = market_orderbooks.get(&outcome) {
                return Ok(Some(orderbook.get_snapshot(market_id, outcome).await?));
            }
        }

        Ok(None)
    }

    pub async fn get_market_price(
        &self,
        market_id: &str,
        outcome: u8,
    ) -> Result<Option<crate::types::MarketPrice>> {
        let orderbooks = self.orderbooks.read().await;
        
        if let Some(market_orderbooks) = orderbooks.get(market_id) {
            if let Some(orderbook) = market_orderbooks.get(&outcome) {
                return Ok(Some(orderbook.get_market_price(market_id, outcome).await?));
            }
        }

        Ok(None)
    }

    pub async fn run(&self) -> Result<()> {
        info!("Matching engine started");

        // Restore orderbooks from database on startup
        self.restore_orderbooks().await?;

        // Main event loop - could add periodic tasks here
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
            
            // Periodic tasks:
            // 1. Expire old orders
            // 2. Update market prices
            // 3. Health checks
            self.expire_orders().await?;
        }
    }

    async fn restore_orderbooks(&self) -> Result<()> {
        info!("Restoring orderbooks from database...");
        
        let active_orders = self.database.get_active_orders().await?;
        let mut orderbooks = self.orderbooks.write().await;

        for order in active_orders {
            let market_orderbooks = orderbooks
                .entry(order.market_id.clone())
                .or_insert_with(BTreeMap::new);
            
            let orderbook = market_orderbooks
                .entry(order.outcome)
                .or_insert_with(OrderBook::new);

            orderbook.add_order(order).await?;
        }

        info!("Restored {} markets", orderbooks.len());
        Ok(())
    }

    async fn expire_orders(&self) -> Result<()> {
        let expired_orders = self.database.get_expired_orders().await?;
        let expired_count = expired_orders.len();
        let mut orderbooks = self.orderbooks.write().await;

        for mut order in expired_orders {
            // Remove from orderbook
            if let Some(market_orderbooks) = orderbooks.get_mut(&order.market_id) {
                if let Some(orderbook) = market_orderbooks.get_mut(&order.outcome) {
                    orderbook.remove_order(order.order_id).await?;
                }
            }

            // Update status in database
            order.status = OrderStatus::Expired;
            self.database.update_order(&order).await?;
        }

        if expired_count > 0 {
            info!("Expired {} orders", expired_count);
        }

        Ok(())
    }
}