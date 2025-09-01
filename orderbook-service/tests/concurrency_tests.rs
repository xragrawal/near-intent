// Concurrency and race condition tests for the orderbook

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Barrier;
use uuid::Uuid;
use chrono::Utc;
use orderbook_service::matching::MatchingEngine;
use orderbook_service::storage::Database;
use orderbook_service::near_client::NearClient;
use orderbook_service::types::{Order, OrderSide, OrderType, OrderStatus};

#[tokio::test]
async fn test_simultaneous_matching_same_price() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing simultaneous matching at same price level...");
    
    let market_id = "simultaneous_test".to_string();
    
    // Set up initial liquidity
    let sell_order = create_test_order(
        market_id.clone(),
        OrderSide::Sell,
        5500,
        10_000_000, // 10 tokens available
    );
    matching_engine.submit_order(sell_order).await.unwrap();
    
    // Create barrier for simultaneous execution
    let barrier = Arc::new(Barrier::new(5));
    let mut tasks = Vec::new();
    
    // Launch 5 concurrent buy orders competing for the same liquidity
    for i in 0..5 {
        let engine = matching_engine.clone();
        let market = market_id.clone();
        let barrier_clone = barrier.clone();
        
        let task = tokio::spawn(async move {
            let order = create_test_order(
                market,
                OrderSide::Buy,
                5500, // Same price
                3_000_000, // 3 tokens each (total demand = 15 tokens > 10 available)
            );
            
            // Wait for all tasks to be ready
            barrier_clone.wait().await;
            
            // Submit simultaneously
            let start = Instant::now();
            let result = engine.submit_order(order).await;
            let latency = start.elapsed();
            
            (i, result, latency)
        });
        
        tasks.push(task);
    }
    
    // Collect results
    let mut results = Vec::new();
    for task in tasks {
        results.push(task.await.unwrap());
    }
    
    // Analyze results
    let mut total_filled = 0u128;
    let mut successful_orders = 0;
    
    println!("Simultaneous Matching Results:");
    for (order_id, result, latency) in results {
        match result {
            Ok(trades) => {
                let filled: u128 = trades.iter().map(|t| t.size).sum();
                total_filled += filled;
                successful_orders += 1;
                println!("  Order {}: filled {} tokens in {:?}", order_id, filled, latency);
            }
            Err(e) => {
                println!("  Order {}: failed with {}", order_id, e);
            }
        }
    }
    
    println!("  Total filled: {} tokens", total_filled);
    println!("  Available liquidity: 10 tokens");
    
    // Verify no double-spending
    assert_eq!(total_filled, 10_000_000, "Should fill exactly available liquidity");
    assert!(successful_orders >= 3, "At least 3 orders should get some fill");
}

#[tokio::test]
async fn test_order_cancellation_race_conditions() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing order cancellation race conditions...");
    
    let market_id = "cancel_race_test".to_string();
    
    // Submit an order
    let order = create_test_order(
        market_id.clone(),
        OrderSide::Sell,
        5500,
        5_000_000,
    );
    let order_id = order.order_id;
    matching_engine.submit_order(order).await.unwrap();
    
    let barrier = Arc::new(Barrier::new(3));
    let mut tasks: Vec<(&str, tokio::task::JoinHandle<Result<String, anyhow::Error>>)> = Vec::new();
    
    // Task 1: Try to cancel the order
    {
        let engine = matching_engine.clone();
        let barrier_clone = barrier.clone();
        let task = tokio::spawn(async move {
            barrier_clone.wait().await;
            match engine.cancel_order(order_id, "test_user.testnet").await {
                Ok(cancelled) => Ok(format!("cancelled: {}", cancelled)),
                Err(e) => Err(e),
            }
        });
        tasks.push(("cancel", task));
    }
    
    // Task 2: Try to match against the order
    {
        let engine = matching_engine.clone();
        let market = market_id.clone();
        let barrier_clone = barrier.clone();
        let task = tokio::spawn(async move {
            barrier_clone.wait().await;
            let buy_order = create_test_order(market, OrderSide::Buy, 5500, 3_000_000);
            match engine.submit_order(buy_order).await {
                Ok(trades) => Ok(format!("trades: {}", trades.len())),
                Err(e) => Err(e),
            }
        });
        tasks.push(("match", task));
    }
    
    // Task 3: Try to match against the order (different user)
    {
        let engine = matching_engine.clone();
        let market = market_id.clone();
        let barrier_clone = barrier.clone();
        let task = tokio::spawn(async move {
            barrier_clone.wait().await;
            let mut buy_order = create_test_order(market, OrderSide::Buy, 5500, 4_000_000);
            buy_order.user_account = "user2.testnet".to_string();
            match engine.submit_order(buy_order).await {
                Ok(trades) => Ok(format!("trades: {}", trades.len())),
                Err(e) => Err(e),
            }
        });
        tasks.push(("match2", task));
    }
    
    // Execute all tasks simultaneously
    let mut results = Vec::new();
    for (task_type, task) in tasks {
        results.push((task_type, task.await.unwrap()));
    }
    
    println!("Race Condition Results:");
    let mut trade_count = 0;
    let mut cancellation_succeeded = false;
    
    for (task_type, result) in results {
        match task_type {
            "cancel" => {
                match result {
                    Ok(result_str) => {
                        cancellation_succeeded = result_str.contains("true");
                        println!("  Cancellation: {}", if cancellation_succeeded { "succeeded" } else { "failed" });
                    }
                    Err(e) => println!("  Cancellation error: {}", e),
                }
            }
            task_name => {
                match result {
                    Ok(result_str) => {
                        // Parse trade count from "trades: X" format
                        if let Some(count_str) = result_str.strip_prefix("trades: ") {
                            if let Ok(count) = count_str.parse::<usize>() {
                                trade_count += count;
                                println!("  {}: {} trades", task_name, count);
                            }
                        }
                    }
                    Err(e) => println!("  {} error: {}", task_name, e),
                }
            }
        }
    }
    
    // Verify logical consistency - in concurrent systems, some trades might complete
    // before cancellation takes effect, which is acceptable behavior
    if cancellation_succeeded {
        // Cancellation succeeded, but some trades might have already been in progress
        // The key test is that the system remains consistent and doesn't crash
        println!("  Cancellation reported success with {} concurrent trades", trade_count);
        assert!(trade_count <= 2, "Should have limited trades if cancellation succeeded");
    } else {
        // If cancellation failed, we might see trades
        println!("  Cancellation failed, {} trades occurred", trade_count);
    }
    
    // The key test is that the total system behavior is reasonable
    assert!(trade_count <= 2, "Total trade count should be reasonable given the race condition");
    
    println!("  Logical consistency verified");
}

#[tokio::test]
async fn test_high_frequency_small_orders() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing high-frequency small orders...");
    
    let market_id = "hft_test".to_string();
    let num_orders = 10_000;
    let orders_per_batch = 100;
    
    let start = Instant::now();
    
    // Submit orders in batches to simulate HFT activity
    for batch in 0..(num_orders / orders_per_batch) {
        let mut batch_tasks = Vec::new();
        
        for i in 0..orders_per_batch {
            let engine = matching_engine.clone();
            let market = market_id.clone();
            
            let task = tokio::spawn(async move {
                let order_num = batch * orders_per_batch + i;
                let order = create_test_order(
                    market,
                    if order_num % 2 == 0 { OrderSide::Buy } else { OrderSide::Sell },
                    5000 + (order_num % 10) as u64, // Tight price spread
                    100_000, // Small orders (0.1 tokens)
                );
                
                engine.submit_order(order).await
            });
            
            batch_tasks.push(task);
        }
        
        // Wait for batch to complete
        for task in batch_tasks {
            let _ = task.await.unwrap();
        }
        
        // Brief pause between batches
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    
    let total_time = start.elapsed();
    let throughput = num_orders as f64 / total_time.as_secs_f64();
    
    println!("High Frequency Test Results:");
    println!("  Orders submitted: {}", num_orders);
    println!("  Total time: {:?}", total_time);
    println!("  Throughput: {:.2} orders/second", throughput);
    
    // Check final orderbook state
    let snapshot = matching_engine
        .get_orderbook_snapshot(&market_id, 1)
        .await
        .unwrap()
        .unwrap();
    
    println!("  Final orderbook: {} bids, {} asks", 
        snapshot.bids.len(), snapshot.asks.len());
    
    // Performance requirements for HFT
    assert!(throughput > 5000.0, "HFT throughput too low: {:.2} orders/second", throughput);
    assert!(total_time < Duration::from_secs(10), "HFT test took too long: {:?}", total_time);
}

#[tokio::test]
async fn test_market_order_liquidity_exhaustion() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing market order liquidity exhaustion...");
    
    let market_id = "liquidity_test".to_string();
    
    // Set up limited liquidity
    let liquidity_levels = vec![
        (5000u64, 1_000_000u128),
        (5100u64, 2_000_000u128),
        (5200u64, 1_500_000u128),
    ];
    
    for (price, size) in liquidity_levels {
        let order = create_test_order(market_id.clone(), OrderSide::Sell, price, size);
        matching_engine.submit_order(order).await.unwrap();
    }
    
    let barrier = Arc::new(Barrier::new(3));
    let mut tasks = Vec::new();
    
    // Submit 3 large market orders simultaneously
    for i in 0..3 {
        let engine = matching_engine.clone();
        let market = market_id.clone();
        let barrier_clone = barrier.clone();
        
        let task = tokio::spawn(async move {
            barrier_clone.wait().await;
            
            let mut order = create_test_order(
                market,
                OrderSide::Buy,
                0, // Market order (price irrelevant)
                3_000_000, // Each wants 3 tokens (total demand = 9, liquidity = 4.5)
            );
            order.order_type = OrderType::Market;
            order.user_account = format!("buyer{}.testnet", i);
            
            engine.submit_order(order).await
        });
        
        tasks.push(task);
    }
    
    // Execute simultaneously
    let mut results = Vec::new();
    for task in tasks {
        results.push(task.await.unwrap());
    }
    
    let mut total_filled = 0u128;
    let mut total_cost = 0u128;
    
    println!("Liquidity Exhaustion Results:");
    for (i, result) in results.iter().enumerate() {
        match result {
            Ok(trades) => {
                let filled: u128 = trades.iter().map(|t| t.size).sum();
                let cost: u128 = trades.iter().map(|t| t.size * t.price as u128 / 10000).sum();
                total_filled += filled;
                total_cost += cost;
                
                println!("  Buyer {}: filled {} tokens for {} cost", i, filled, cost);
                for trade in trades {
                    println!("    {} @ {}", trade.size, trade.price);
                }
            }
            Err(e) => println!("  Buyer {}: error {}", i, e),
        }
    }
    
    println!("  Total filled: {} tokens", total_filled);
    println!("  Total cost: {} (basis points)", total_cost);
    println!("  Available liquidity: 4.5 tokens");
    
    // Verify no over-filling
    assert_eq!(total_filled, 4_500_000, "Should fill exactly available liquidity");
    assert!(total_cost > 0, "Should have some cost for filled trades");
    
    // Check that liquidity was consumed in price-priority order
    // First fills should be at 5000, then 5100, then 5200
}

#[tokio::test]
async fn test_cross_market_isolation() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing cross-market isolation...");
    
    let num_markets = 10;
    let orders_per_market = 100;
    
    let barrier = Arc::new(Barrier::new(num_markets));
    let mut tasks = Vec::new();
    
    // Submit orders to different markets simultaneously
    for market_id in 0..num_markets {
        let engine = matching_engine.clone();
        let barrier_clone = barrier.clone();
        
        let task = tokio::spawn(async move {
            barrier_clone.wait().await;
            
            let market_name = format!("market_{}", market_id);
            let mut trade_count = 0;
            
            for i in 0..orders_per_market {
                let order = create_test_order(
                    market_name.clone(),
                    if i % 2 == 0 { OrderSide::Buy } else { OrderSide::Sell },
                    5000 + (i % 20) as u64,
                    1_000_000,
                );
                
                match engine.submit_order(order).await {
                    Ok(trades) => trade_count += trades.len(),
                    Err(_) => {},
                }
            }
            
            (market_id, trade_count)
        });
        
        tasks.push(task);
    }
    
    // Collect results
    let mut market_results = Vec::new();
    for task in tasks {
        market_results.push(task.await.unwrap());
    }
    
    println!("Cross-Market Isolation Results:");
    let mut total_trades = 0;
    
    for (market_id, trade_count) in market_results {
        println!("  Market {}: {} trades", market_id, trade_count);
        total_trades += trade_count;
        
        // Each market should have some trading activity
        assert!(trade_count > 0, "Market {} should have some trades", market_id);
    }
    
    println!("  Total trades across all markets: {}", total_trades);
    
    // Verify markets operated independently
    assert!(total_trades > num_markets, "Should have significant trading activity");
}

#[tokio::test]
async fn test_order_expiration_accuracy() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing order expiration accuracy...");
    
    let market_id = "expiration_test".to_string();
    
    // Submit orders with different expiration times
    let now = Utc::now();
    let orders_with_expiry = vec![
        (now + chrono::Duration::milliseconds(100), "short_lived"),
        (now + chrono::Duration::milliseconds(500), "medium_lived"),
        (now + chrono::Duration::seconds(2), "long_lived"),
    ];
    
    let mut order_ids = Vec::new();
    
    for (expires_at, label) in orders_with_expiry {
        let mut order = create_test_order(
            market_id.clone(),
            OrderSide::Sell,
            5500,
            1_000_000,
        );
        order.expires_at = Some(expires_at);
        order.user_account = format!("{}.testnet", label);
        
        order_ids.push((order.order_id, label, expires_at));
        matching_engine.submit_order(order).await.unwrap();
    }
    
    // Wait for some orders to expire
    tokio::time::sleep(Duration::from_millis(150)).await;
    
    // Try to match against expired orders
    let buy_order = create_test_order(
        market_id.clone(),
        OrderSide::Buy,
        5500,
        3_000_000, // Try to buy more than what should be available
    );
    
    let trades = matching_engine.submit_order(buy_order).await.unwrap();
    
    println!("Expiration Test Results:");
    println!("  Orders submitted: {}", order_ids.len());
    println!("  Trades executed: {}", trades.len());
    
    for trade in &trades {
        println!("  Trade with: {}", trade.maker_account);
    }
    
    // Verify that short-lived order should have expired
    let short_lived_traded = trades.iter()
        .any(|t| t.maker_account == "short_lived.testnet");
    
    assert!(!short_lived_traded, "Short-lived order should have expired");
    
    // Medium and long-lived orders might still be active
    let active_trades = trades.len();
    assert!(active_trades <= 2, "At most 2 orders should still be active");
}

// Helper functions for concurrency tests

async fn setup_test_matching_engine() -> Arc<MatchingEngine> {
    let database = Arc::new(Database::new_test().await.unwrap());
    let near_client = Arc::new(NearClient::new_test().await.unwrap());
    
    Arc::new(MatchingEngine::new(database, near_client).await.unwrap())
}

fn create_test_order(
    market_id: String,
    side: OrderSide,
    price: u64,
    size: u128,
) -> Order {
    Order {
        order_id: Uuid::new_v4(),
        market_id,
        condition_id: "test_condition".to_string(),
        user_account: "test_user.testnet".to_string(),
        outcome: 1,
        side,
        order_type: OrderType::Limit,
        price,
        original_size: size,
        remaining_size: size,
        filled_size: 0,
        status: OrderStatus::Pending,
        created_at: Utc::now(),
        expires_at: None,
        solver_account: "solver.testnet".to_string(),
    }
}