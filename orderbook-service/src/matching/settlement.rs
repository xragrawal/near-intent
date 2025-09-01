// Settlement manager for executing trades on NEAR using CTF contracts

use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::mpsc;
use tokio::time::{interval, Duration};
use uuid::Uuid;
use anyhow::Result;
use tracing::{info, warn, error};

use crate::types::{Trade, SettlementStatus, SettlementBatch, TradeType};
use crate::storage::Database;
use crate::near_client::NearClient;

pub struct SettlementManager {
    database: Arc<Database>,
    near_client: Arc<NearClient>,
    pending_settlements: HashMap<Uuid, SettlementBatch>,
}

impl SettlementManager {
    pub async fn new(
        database: Arc<Database>,
        near_client: Arc<NearClient>,
    ) -> Result<Self> {
        Ok(Self {
            database,
            near_client,
            pending_settlements: HashMap::new(),
        })
    }

    pub async fn run(&self, mut trade_receiver: mpsc::UnboundedReceiver<Trade>) -> Result<()> {
        info!("Settlement manager started");

        // Create batch settlement timer (every 5 seconds)
        let mut settlement_timer = interval(Duration::from_secs(5));

        // Create retry timer (every 30 seconds)
        let mut retry_timer = interval(Duration::from_secs(30));

        let mut pending_trades = Vec::new();

        loop {
            tokio::select! {
                // New trade to settle
                trade = trade_receiver.recv() => {
                    if let Some(trade) = trade {
                        pending_trades.push(trade);
                        
                        // If we have enough trades, settle immediately
                        if pending_trades.len() >= 10 {
                            self.settle_trades_batch(std::mem::take(&mut pending_trades)).await?;
                        }
                    }
                }
                
                // Periodic batch settlement
                _ = settlement_timer.tick() => {
                    if !pending_trades.is_empty() {
                        self.settle_trades_batch(std::mem::take(&mut pending_trades)).await?;
                    }
                }
                
                // Retry failed settlements
                _ = retry_timer.tick() => {
                    self.retry_failed_settlements().await?;
                }
            }
        }
    }

    async fn settle_trades_batch(&self, trades: Vec<Trade>) -> Result<()> {
        if trades.is_empty() {
            return Ok(());
        }

        info!("Settling batch of {} trades", trades.len());

        // Group trades by type for efficient settlement
        let mut direct_matches = Vec::new();
        let mut minting_trades = Vec::new();
        let mut burning_trades = Vec::new();

        for trade in trades {
            match trade.trade_type {
                TradeType::DirectMatch => direct_matches.push(trade),
                TradeType::Minting => minting_trades.push(trade),
                TradeType::Burning => burning_trades.push(trade),
            }
        }

        // Settle each type
        if !direct_matches.is_empty() {
            self.settle_direct_matches(direct_matches).await?;
        }
        if !minting_trades.is_empty() {
            self.settle_minting_trades(minting_trades).await?;
        }
        if !burning_trades.is_empty() {
            self.settle_burning_trades(burning_trades).await?;
        }

        Ok(())
    }

    async fn settle_direct_matches(&self, trades: Vec<Trade>) -> Result<()> {
        // Batch direct position transfers
        for trade in trades {
            // Update status to settling
            self.update_trade_status(&trade, SettlementStatus::Settling).await?;

            // Call solver contract to execute the trade
            match self.near_client.execute_direct_trade(&trade).await {
                Ok(tx_hash) => {
                    // Update with transaction hash
                    self.update_trade_settlement(&trade, SettlementStatus::Settled, Some(tx_hash.clone())).await?;
                    info!("Direct trade {} settled: {}", trade.trade_id, tx_hash);
                }
                Err(e) => {
                    error!("Failed to settle direct trade {}: {}", trade.trade_id, e);
                    self.update_trade_status(&trade, SettlementStatus::Failed).await?;
                }
            }
        }

        Ok(())
    }

    async fn settle_minting_trades(&self, trades: Vec<Trade>) -> Result<()> {
        // Group by condition_id for efficient CTF calls
        let mut by_condition: HashMap<String, Vec<Trade>> = HashMap::new();
        
        for trade in trades {
            by_condition.entry(trade.condition_id.clone())
                .or_default()
                .push(trade);
        }

        for (condition_id, condition_trades) in by_condition {
            // Calculate total amount to mint for this condition
            let total_amount: u128 = condition_trades.iter()
                .map(|t| t.size)
                .sum();

            // Update status to settling
            for trade in &condition_trades {
                self.update_trade_status(trade, SettlementStatus::Settling).await?;
            }

            // Call CTF to split positions
            match self.near_client.split_position(&condition_id, total_amount).await {
                Ok(tx_hash) => {
                    // Update all trades in this batch
                    for trade in condition_trades {
                        self.update_trade_settlement(&trade, SettlementStatus::Settled, Some(tx_hash.clone())).await?;
                    }
                    info!("Minting batch for condition {} settled: {}", condition_id, tx_hash);
                }
                Err(e) => {
                    error!("Failed to settle minting batch for condition {}: {}", condition_id, e);
                    for trade in condition_trades {
                        self.update_trade_status(&trade, SettlementStatus::Failed).await?;
                    }
                }
            }
        }

        Ok(())
    }

    async fn settle_burning_trades(&self, trades: Vec<Trade>) -> Result<()> {
        // Similar to minting, group by condition_id
        let mut by_condition: HashMap<String, Vec<Trade>> = HashMap::new();
        
        for trade in trades {
            by_condition.entry(trade.condition_id.clone())
                .or_default()
                .push(trade);
        }

        for (condition_id, condition_trades) in by_condition {
            let total_amount: u128 = condition_trades.iter()
                .map(|t| t.size)
                .sum();

            for trade in &condition_trades {
                self.update_trade_status(trade, SettlementStatus::Settling).await?;
            }

            // Call CTF to merge positions
            match self.near_client.merge_positions(&condition_id, total_amount).await {
                Ok(tx_hash) => {
                    for trade in condition_trades {
                        self.update_trade_settlement(&trade, SettlementStatus::Settled, Some(tx_hash.clone())).await?;
                    }
                    info!("Burning batch for condition {} settled: {}", condition_id, tx_hash);
                }
                Err(e) => {
                    error!("Failed to settle burning batch for condition {}: {}", condition_id, e);
                    for trade in condition_trades {
                        self.update_trade_status(&trade, SettlementStatus::Failed).await?;
                    }
                }
            }
        }

        Ok(())
    }

    async fn retry_failed_settlements(&self) -> Result<()> {
        let failed_trades = self.database.get_failed_trades().await?;
        
        if failed_trades.is_empty() {
            return Ok(());
        }

        warn!("Retrying {} failed settlements", failed_trades.len());

        // Group by settlement type and retry
        let mut direct_matches = Vec::new();
        let mut minting_trades = Vec::new();
        let mut burning_trades = Vec::new();

        for trade in failed_trades {
            // Reset status to pending for retry
            self.update_trade_status(&trade, SettlementStatus::Pending).await?;

            match trade.trade_type {
                TradeType::DirectMatch => direct_matches.push(trade),
                TradeType::Minting => minting_trades.push(trade),
                TradeType::Burning => burning_trades.push(trade),
            }
        }

        // Retry each type
        if !direct_matches.is_empty() {
            self.settle_direct_matches(direct_matches).await?;
        }
        if !minting_trades.is_empty() {
            self.settle_minting_trades(minting_trades).await?;
        }
        if !burning_trades.is_empty() {
            self.settle_burning_trades(burning_trades).await?;
        }

        Ok(())
    }

    async fn update_trade_status(&self, trade: &Trade, status: SettlementStatus) -> Result<()> {
        self.database.update_trade_settlement_status(trade.trade_id, status, None).await
    }

    async fn update_trade_settlement(
        &self,
        trade: &Trade,
        status: SettlementStatus,
        tx_hash: Option<String>,
    ) -> Result<()> {
        self.database.update_trade_settlement_status(trade.trade_id, status, tx_hash).await
    }
}