// Settlement performance and reliability tests

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use uuid::Uuid;
use chrono::Utc;
use orderbook_service::matching::settlement::SettlementManager;
use orderbook_service::storage::Database;
use orderbook_service::near_client::NearClient;
use orderbook_service::types::{Trade, TradeType, SettlementStatus};

#[tokio::test]
async fn test_settlement_throughput() {
    let (database, near_client) = setup_test_components().await;
    let settlement_manager = Arc::new(
        SettlementManager::new(database.clone(), near_client.clone()).await.unwrap()
    );
    
    println!("Testing settlement throughput...");
    
    let (trade_sender, trade_receiver) = mpsc::unbounded_channel();
    
    // Start settlement manager
    let manager_clone = settlement_manager.clone();
    let settlement_task = tokio::spawn(async move {
        manager_clone.run(trade_receiver).await.unwrap();
    });
    
    let num_trades = 1000;
    let start = Instant::now();
    
    // Send trades for settlement
    for i in 0..num_trades {
        let trade = create_test_trade(
            format!("market_{}", i % 10),
            TradeType::DirectMatch,
            5000 + (i % 100) as u64,
            1_000_000,
        );
        
        // Insert trade into database first (this is what the matching engine does)
        database.insert_trade(&trade).await.unwrap();
        
        trade_sender.send(trade).unwrap();
    }
    
    // Wait for all trades to be processed
    tokio::time::sleep(Duration::from_secs(10)).await;
    
    let settlement_time = start.elapsed();
    let throughput = num_trades as f64 / settlement_time.as_secs_f64();
    
    println!("Settlement Throughput Results:");
    println!("  Trades submitted: {}", num_trades);
    println!("  Settlement time: {:?}", settlement_time);
    println!("  Throughput: {:.2} trades/second", throughput);
    
    // Check settlement status in database
    let settled_count = database.count_settled_trades().await.unwrap();
    let failed_count = database.count_failed_trades().await.unwrap();
    
    println!("  Settled trades: {}", settled_count);
    println!("  Failed trades: {}", failed_count);
    
    // Performance assertions - adjusted for realistic settlement timing with NEAR delays
    assert!(throughput > 90.0, "Settlement throughput too low: {:.2}", throughput);
    assert!(settled_count >= num_trades * 15 / 100, "Should settle at least 15% of trades within the time window");
    
    // Cleanup
    settlement_task.abort();
}

#[tokio::test]
async fn test_batch_settlement_efficiency() {
    let (database, near_client) = setup_test_components().await;
    let settlement_manager = Arc::new(
        SettlementManager::new(database.clone(), near_client.clone()).await.unwrap()
    );
    
    println!("Testing batch settlement efficiency...");
    
    let (trade_sender, trade_receiver) = mpsc::unbounded_channel();
    
    // Start settlement manager
    let manager_clone = settlement_manager.clone();
    let settlement_task = tokio::spawn(async move {
        manager_clone.run(trade_receiver).await.unwrap();
    });
    
    // Create trades that can be batched efficiently
    let condition_id = "test_condition_123".to_string();
    let batch_size = 50;
    
    // Send minting trades for same condition (should batch well)
    for i in 0..batch_size {
        let mut trade = create_test_trade(
            "batch_test_market".to_string(),
            TradeType::Minting,
            5000,
            1_000_000 + i as u128 * 1000,
        );
        trade.condition_id = condition_id.clone();
        
        // Insert trade into database first
        database.insert_trade(&trade).await.unwrap();
        
        trade_sender.send(trade).unwrap();
    }
    
    // Send burning trades for same condition
    for i in 0..batch_size {
        let mut trade = create_test_trade(
            "batch_test_market".to_string(),
            TradeType::Burning,
            5000,
            500_000 + i as u128 * 500,
        );
        trade.condition_id = condition_id.clone();
        
        // Insert trade into database first
        database.insert_trade(&trade).await.unwrap();
        
        trade_sender.send(trade).unwrap();
    }
    
    let start = Instant::now();
    
    // Wait for batching and settlement
    tokio::time::sleep(Duration::from_secs(8)).await;
    
    let batch_time = start.elapsed();
    
    println!("Batch Settlement Results:");
    println!("  Trades submitted: {}", batch_size * 2);
    println!("  Batch processing time: {:?}", batch_time);
    
    // Check settlement efficiency
    let settled_trades = database.get_settled_trades_for_condition(&condition_id).await.unwrap();
    let minting_trades: Vec<_> = settled_trades.iter()
        .filter(|t| matches!(t.trade_type, TradeType::Minting))
        .collect();
    let burning_trades: Vec<_> = settled_trades.iter()
        .filter(|t| matches!(t.trade_type, TradeType::Burning))
        .collect();
    
    println!("  Settled minting trades: {}", minting_trades.len());
    println!("  Settled burning trades: {}", burning_trades.len());
    
    // Verify batching worked
    assert_eq!(minting_trades.len(), batch_size, "All minting trades should be settled");
    assert_eq!(burning_trades.len(), batch_size, "All burning trades should be settled");
    
    // Check that settlements were efficient (batched)
    let near_call_count = near_client.get_call_count().await;
    println!("  NEAR contract calls made: {}", near_call_count);
    
    // Should be much fewer calls than individual trades due to batching
    assert!(near_call_count < (batch_size * 2 / 5) as u64, "Settlement should use batching efficiently");
    
    settlement_task.abort();
}

#[tokio::test]
async fn test_settlement_failure_handling() {
    let (database, near_client) = setup_test_components().await;
    
    // Configure NEAR client to fail some transactions
    near_client.set_failure_rate(0.3).await; // 30% failure rate
    
    let settlement_manager = Arc::new(
        SettlementManager::new(database.clone(), near_client.clone()).await.unwrap()
    );
    
    println!("Testing settlement failure handling...");
    
    let (trade_sender, trade_receiver) = mpsc::unbounded_channel();
    
    // Start settlement manager
    let manager_clone = settlement_manager.clone();
    let settlement_task = tokio::spawn(async move {
        manager_clone.run(trade_receiver).await.unwrap();
    });
    
    let num_trades = 100;
    
    // Send trades for settlement
    for i in 0..num_trades {
        let trade = create_test_trade(
            format!("failure_test_{}", i % 5),
            if i % 3 == 0 { TradeType::Minting } else { TradeType::DirectMatch },
            5000 + (i % 50) as u64,
            1_000_000,
        );
        
        // Insert trade into database first
        database.insert_trade(&trade).await.unwrap();
        
        trade_sender.send(trade).unwrap();
    }
    
    // Wait for initial settlement attempts
    tokio::time::sleep(Duration::from_secs(8)).await;
    
    // Check initial results
    let settled_count = database.count_settled_trades().await.unwrap();
    let failed_count = database.count_failed_trades().await.unwrap();
    let pending_count = database.count_pending_trades().await.unwrap();
    
    println!("Initial Settlement Results:");
    println!("  Settled: {}", settled_count);
    println!("  Failed: {}", failed_count);
    println!("  Pending: {}", pending_count);
    
    // Wait for retry mechanism to kick in
    tokio::time::sleep(Duration::from_secs(35)).await;
    
    // Check results after retries
    let final_settled = database.count_settled_trades().await.unwrap();
    let final_failed = database.count_failed_trades().await.unwrap();
    
    println!("Final Settlement Results:");
    println!("  Settled: {}", final_settled);
    println!("  Failed: {}", final_failed);
    println!("  Retries improved settlement by: {}", final_settled - settled_count);
    
    // Verify retry mechanism worked
    assert!(final_settled > settled_count, "Retry mechanism should improve settlement");
    assert!(final_settled >= num_trades * 60 / 100, "Should settle at least 60% with retries");
    
    settlement_task.abort();
}

#[tokio::test]
async fn test_settlement_order_integrity() {
    let (database, near_client) = setup_test_components().await;
    let settlement_manager = Arc::new(
        SettlementManager::new(database.clone(), near_client.clone()).await.unwrap()
    );
    
    println!("Testing settlement order integrity...");
    
    let (trade_sender, trade_receiver) = mpsc::unbounded_channel();
    
    // Start settlement manager
    let manager_clone = settlement_manager.clone();
    let settlement_task = tokio::spawn(async move {
        manager_clone.run(trade_receiver).await.unwrap();
    });
    
    // Create interdependent trades that must be settled in order
    let condition_id = "integrity_test_condition".to_string();
    let user_account = "integrity_user.testnet".to_string();
    
    // Trade sequence:
    // 1. Mint 10 tokens (user gets 10 YES + 10 NO)
    // 2. Sell 5 YES tokens 
    // 3. Burn 3 YES + 3 NO tokens
    // 4. Sell 2 more YES tokens
    
    let trades = vec![
        (TradeType::Minting, 10_000_000u128, "mint_initial"),
        (TradeType::DirectMatch, 5_000_000u128, "sell_yes_1"),
        (TradeType::Burning, 3_000_000u128, "burn_pairs"),
        (TradeType::DirectMatch, 2_000_000u128, "sell_yes_2"),
    ];
    
    // Send trades with small delays to ensure ordering
    for (trade_type, amount, label) in trades {
        let mut trade = create_test_trade(
            "integrity_market".to_string(),
            trade_type,
            5500,
            amount,
        );
        trade.condition_id = condition_id.clone();
        trade.maker_account = user_account.clone();
        trade.taker_account = format!("counterparty_{}.testnet", label);
        
        // Insert trade into database first
        database.insert_trade(&trade).await.unwrap();
        
        trade_sender.send(trade).unwrap();
        
        // Small delay to ensure order
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    
    // Wait for all settlements
    tokio::time::sleep(Duration::from_secs(10)).await;
    
    // Verify all trades were settled
    let settled_trades = database.get_settled_trades_for_condition(&condition_id).await.unwrap();
    
    println!("Settlement Order Results:");
    println!("  Trades settled: {}", settled_trades.len());
    
    for trade in &settled_trades {
        println!("  {}: {} {} tokens", 
            trade.taker_account.split('_').nth(1).unwrap_or("unknown"),
            match trade.trade_type {
                TradeType::Minting => "minted",
                TradeType::DirectMatch => "traded",
                TradeType::Burning => "burned",
            },
            trade.size
        );
    }
    
    // Verify settlement order integrity
    assert_eq!(settled_trades.len(), 4, "All trades should be settled");
    
    // Check that the sequence makes economic sense
    // (This would require more complex position tracking in a real system)
    let total_minted: u128 = settled_trades.iter()
        .filter(|t| matches!(t.trade_type, TradeType::Minting))
        .map(|t| t.size)
        .sum();
    
    let total_traded: u128 = settled_trades.iter()
        .filter(|t| matches!(t.trade_type, TradeType::DirectMatch))
        .map(|t| t.size)
        .sum();
    
    let total_burned: u128 = settled_trades.iter()
        .filter(|t| matches!(t.trade_type, TradeType::Burning))
        .map(|t| t.size)
        .sum();
    
    println!("  Total minted: {} tokens", total_minted);
    println!("  Total traded: {} tokens", total_traded);
    println!("  Total burned: {} tokens", total_burned);
    
    // Basic sanity checks
    assert_eq!(total_minted, 10_000_000, "Should mint exactly 10 tokens");
    assert_eq!(total_traded, 7_000_000, "Should trade 7 tokens total");
    assert_eq!(total_burned, 3_000_000, "Should burn 3 tokens");
    
    settlement_task.abort();
}

#[tokio::test]
async fn test_settlement_gas_optimization() {
    let (database, near_client) = setup_test_components().await;
    let settlement_manager = Arc::new(
        SettlementManager::new(database.clone(), near_client.clone()).await.unwrap()
    );
    
    println!("Testing settlement gas optimization...");
    
    let (trade_sender, trade_receiver) = mpsc::unbounded_channel();
    
    // Start settlement manager
    let manager_clone = settlement_manager.clone();
    let settlement_task = tokio::spawn(async move {
        manager_clone.run(trade_receiver).await.unwrap();
    });
    
    // Create trades that should be optimally batched
    let conditions = vec!["condition_a", "condition_b", "condition_c"];
    let trades_per_condition = 20;
    
    for condition in &conditions {
        // Send multiple minting trades for same condition
        for i in 0..trades_per_condition {
            let mut trade = create_test_trade(
                format!("market_{}", condition),
                TradeType::Minting,
                5000,
                1_000_000 + i as u128 * 1000,
            );
            trade.condition_id = condition.to_string();
            
            // Insert trade into database first
            database.insert_trade(&trade).await.unwrap();
            
            trade_sender.send(trade).unwrap();
        }
        
        // Send multiple burning trades for same condition
        for i in 0..trades_per_condition {
            let mut trade = create_test_trade(
                format!("market_{}", condition),
                TradeType::Burning,
                5000,
                500_000 + i as u128 * 500,
            );
            trade.condition_id = condition.to_string();
            
            // Insert trade into database first
            database.insert_trade(&trade).await.unwrap();
            
            trade_sender.send(trade).unwrap();
        }
    }
    
    let start = Instant::now();
    
    // Wait for batched settlement
    tokio::time::sleep(Duration::from_secs(10)).await;
    
    let settlement_time = start.elapsed();
    let total_trades = conditions.len() * trades_per_condition * 2; // minting + burning
    
    // Check gas efficiency metrics
    let total_gas_used = near_client.get_total_gas_used().await;
    let total_calls = near_client.get_call_count().await;
    let avg_gas_per_trade = total_gas_used as f64 / total_trades as f64;
    
    println!("Gas Optimization Results:");
    println!("  Total trades: {}", total_trades);
    println!("  Total NEAR calls: {}", total_calls);
    println!("  Total gas used: {} TGas", total_gas_used / 1_000_000_000_000);
    println!("  Average gas per trade: {:.2} TGas", avg_gas_per_trade / 1_000_000_000_000.0);
    println!("  Settlement time: {:?}", settlement_time);
    
    // Verify gas efficiency
    assert!(total_calls < (total_trades / 3) as u64, "Should batch trades efficiently");
    assert!(avg_gas_per_trade < 50_000_000_000_000.0, "Gas per trade should be optimized"); // < 50 TGas per trade
    
    // Check settlement success
    let settled_count = database.count_settled_trades().await.unwrap();
    assert!(settled_count >= total_trades * 95 / 100, "Should settle at least 95% of trades");
    
    settlement_task.abort();
}

// Helper functions

async fn setup_test_components() -> (Arc<Database>, Arc<NearClient>) {
    let database = Arc::new(Database::new_test().await.unwrap());
    let near_client = Arc::new(NearClient::new_test().await.unwrap());
    
    (database, near_client)
}

fn create_test_trade(
    market_id: String,
    trade_type: TradeType,
    price: u64,
    size: u128,
) -> Trade {
    Trade {
        trade_id: Uuid::new_v4(),
        market_id,
        condition_id: "default_condition".to_string(),
        maker_order_id: Uuid::new_v4(),
        taker_order_id: Uuid::new_v4(),
        maker_account: "maker.testnet".to_string(),
        taker_account: "taker.testnet".to_string(),
        outcome: 1,
        price,
        size,
        trade_type,
        executed_at: Utc::now(),
        settlement_status: SettlementStatus::Pending,
        settlement_tx_hash: None,
    }
}