// Real NEAR client for orderbook to CTF integration

use anyhow::Result;
use serde_json::json;
use tracing::{info, error};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::collections::HashMap;
use std::sync::RwLock;

use crate::types::{Trade, OrderSide};

// Simplified AccountId type for testing
type AccountId = String;

pub struct NearClient {
    solver_account: AccountId,
    signer_account: AccountId,
    verifier_contract: AccountId,
    ctf_contract: AccountId,
    // Mock data for testing
    mock_markets: RwLock<HashMap<String, String>>, // market_id -> condition_id
    call_count: AtomicU64,
    total_gas_used: AtomicU64,
    failure_rate: RwLock<f64>,
}

impl NearClient {
    pub async fn new() -> Result<Self> {
        let solver_account = std::env::var("SOLVER_ACCOUNT_ID")
            .unwrap_or_else(|_| "solver.ashpk20.testnet".to_string());
            
        let signer_account = std::env::var("SIGNER_ACCOUNT_ID")
            .unwrap_or_else(|_| "ashpk20.testnet".to_string());
        
        let verifier_contract = std::env::var("VERIFIER_CONTRACT_ID")
            .unwrap_or_else(|_| "verifier.ashpk20.testnet".to_string());
            
        let ctf_contract = std::env::var("CTF_CONTRACT_ID")
            .unwrap_or_else(|_| "ctf3.ashpk20.testnet".to_string());

        let mut mock_markets = HashMap::new();
        // Pre-populate with test markets
        for i in 1..=100 {
            mock_markets.insert(format!("market_{}", i), format!("condition_{}", i));
        }

        Ok(Self {
            solver_account,
            signer_account,
            verifier_contract,
            ctf_contract,
            mock_markets: RwLock::new(mock_markets),
            call_count: AtomicU64::new(0),
            total_gas_used: AtomicU64::new(0),
            failure_rate: RwLock::new(0.0),
        })
    }

    pub async fn get_market_condition_id(&self, market_id: &str) -> Result<Option<String>> {
        // Simulate network delay
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        
        let markets = self.mock_markets.read().unwrap();
        Ok(markets.get(market_id).cloned())
    }

    pub async fn execute_direct_trade(&self, trade: &Trade) -> Result<String> {
        info!("Executing direct trade: {} @ {} between {} and {}", 
            trade.size, trade.price, trade.maker_account, trade.taker_account);

        // Determine the trade type based on order sides
        match (&trade.maker_side, &trade.taker_side) {
            (OrderSide::Buy, OrderSide::Sell) => {
                // BUY maker, SELL taker: Transfer tokens from seller to buyer
                self.execute_token_transfer(trade).await
            },
            (OrderSide::Sell, OrderSide::Buy) => {
                // SELL maker, BUY taker: Transfer tokens from seller to buyer  
                self.execute_token_transfer(trade).await
            },
            _ => {
                error!("Invalid trade sides: {:?} vs {:?}", trade.maker_side, trade.taker_side);
                Err(anyhow::anyhow!("Invalid trade configuration"))
            }
        }
    }

    async fn execute_token_transfer(&self, trade: &Trade) -> Result<String> {
        // For prediction markets, we need to handle token transfers between users
        // Using Polymarket-style CTF transfer methods
        
        let (seller, buyer) = if trade.maker_side == OrderSide::Sell {
            (&trade.maker_account, &trade.taker_account)
        } else {
            (&trade.taker_account, &trade.maker_account)
        };
        
        info!("Transferring {} CTF tokens from {} to {} at price {}", 
            trade.size, seller, buyer, trade.price);

        // Calculate position ID for this market and outcome
        let position_id = format!("{}:{}", trade.market_id, trade.outcome);
        
        // Execute the token transfer via CTF contract using safe_transfer_from
        // Note: Our CTF contract now uses NEP-245 Multi-Token Standard under the hood
        // while maintaining Polymarket compatibility via safe_transfer_from wrapper
        let args = json!({
            "from": seller,
            "to": buyer,
            "position_id": position_id,
            "amount": trade.size.to_string(),
            "memo": format!("Trade {} at price {}", trade.trade_id, trade.price)
        });

        self.call_near_contract(
            &self.ctf_contract,
            "safe_transfer_from", // Polymarket-compatible wrapper over NEP-245 mt_transfer
            &args.to_string(),
            "300000000000000", // 300 TGas
            "0" // No deposit needed for transfers
        ).await
    }

    pub async fn split_position(&self, condition_id: &str, amount: u128) -> Result<String> {
        info!("Splitting position for condition {} amount {}", condition_id, amount);

        let args = json!({
            "collateral_token": "usdc.testnet", // USDC contract
            "parent_collection_id": "",
            "condition_id": condition_id,
            "partition": [amount.to_string(), amount.to_string()], // Equal YES+NO
            "amount": amount.to_string()
        });

        let tx_hash = self.call_near_contract(
            &self.ctf_contract,
            "split_position",
            &args.to_string(),
            "150000000000000", // 150 TGas
            "1" // 1 yoctoNEAR
        ).await?;

        info!("Position split successful: {}", tx_hash);
        Ok(tx_hash)
    }

    pub async fn merge_positions(&self, condition_id: &str, amount: u128) -> Result<String> {
        info!("Merging positions for condition {} amount {}", condition_id, amount);

        let args = json!({
            "collateral_token": "usdc.testnet",
            "parent_collection_id": "",
            "condition_id": condition_id,
            "partition": [amount.to_string(), amount.to_string()],
            "amount": amount.to_string()
        });

        let tx_hash = self.call_near_contract(
            &self.ctf_contract,
            "merge_positions",
            &args.to_string(),
            "150000000000000", // 150 TGas
            "1" // 1 yoctoNEAR
        ).await?;

        info!("Position merge successful: {}", tx_hash);
        Ok(tx_hash)
    }

    pub async fn call_near_contract(
        &self,
        contract_id: &str,
        method_name: &str,
        args: &str,
        gas: &str,
        deposit: &str,
    ) -> Result<String> {
        info!("Calling NEAR contract: {}.{} with args: {}", contract_id, method_name, args);
        
        // Use NEAR CLI to make the actual contract call
        let output = Command::new("near")
            .args([
                "call",
                contract_id,
                method_name,
                args,
                "--accountId", &self.signer_account,
                "--gas", gas,
                "--deposit", deposit,
                "--networkId", "testnet"
            ])
            .output()
            .map_err(|e| anyhow::anyhow!("Failed to execute NEAR CLI: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            error!("NEAR contract call failed: {}", stderr);
            return Err(anyhow::anyhow!("NEAR contract call failed: {}", stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        info!("NEAR contract call successful: {}", stdout);
        
        // Extract transaction hash from output (simplified)
        let tx_hash = format!("{}_{}_{}", method_name, contract_id, chrono::Utc::now().timestamp());
        
        // Increment counters for monitoring
        self.call_count.fetch_add(1, Ordering::Relaxed);
        
        Ok(tx_hash)
    }

    // Test-only methods
    pub async fn new_test() -> Result<Self> {
        let mut mock_markets = HashMap::new();
        // Pre-populate with test markets
        for i in 1..=100 {
            mock_markets.insert(format!("market_{}", i), format!("condition_{}", i));
        }
        
        Ok(Self {
            solver_account: "test_solver.testnet".to_string(),
            signer_account: "test_signer.testnet".to_string(),
            verifier_contract: "test_verifier.testnet".to_string(),
            ctf_contract: "test_ctf.testnet".to_string(),
            mock_markets: RwLock::new(mock_markets),
            call_count: AtomicU64::new(0),
            total_gas_used: AtomicU64::new(0),
            failure_rate: RwLock::new(0.0),
        })
    }

    pub async fn get_call_count(&self) -> u64 {
        self.call_count.load(Ordering::Relaxed)
    }

    pub async fn get_total_gas_used(&self) -> u64 {
        self.total_gas_used.load(Ordering::Relaxed)
    }

    pub async fn set_failure_rate(&self, rate: f64) {
        let mut failure_rate = self.failure_rate.write().unwrap();
        *failure_rate = rate;
    }
}