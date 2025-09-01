// Performance and load tests for the orderbook service

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;
use uuid::Uuid;
use chrono::Utc;
use orderbook_service::matching::MatchingEngine;
use orderbook_service::storage::Database;
use orderbook_service::near_client::NearClient;
use orderbook_service::types::{Order, OrderSide, OrderType, OrderStatus};

#[tokio::test]
async fn test_order_submission_latency() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing order submission latency...");
    
    let mut latencies = Vec::new();
    let num_orders = 1000;
    
    for i in 0..num_orders {
        let order = create_test_order(
            format!("market_{}", i % 10), // 10 different markets
            if i % 2 == 0 { OrderSide::Buy } else { OrderSide::Sell },
            5000 + (i % 1000) as u64, // Varying prices
            1_000_000, // 1 token
        );
        
        let start = Instant::now();
        let _ = matching_engine.submit_order(order).await.unwrap();
        let latency = start.elapsed();
        
        latencies.push(latency);
    }
    
    // Calculate statistics
    latencies.sort();
    let avg_latency = latencies.iter().sum::<Duration>() / latencies.len() as u32;
    let p50_latency = latencies[latencies.len() / 2];
    let p95_latency = latencies[latencies.len() * 95 / 100];
    let p99_latency = latencies[latencies.len() * 99 / 100];
    let max_latency = latencies[latencies.len() - 1];
    
    println!("Order Submission Latency Results:");
    println!("  Orders processed: {}", num_orders);
    println!("  Average latency: {:?}", avg_latency);
    println!("  P50 latency: {:?}", p50_latency);
    println!("  P95 latency: {:?}", p95_latency);
    println!("  P99 latency: {:?}", p99_latency);
    println!("  Max latency: {:?}", max_latency);
    
    // Performance assertions
    assert!(avg_latency < Duration::from_millis(10), "Average latency too high: {:?}", avg_latency);
    assert!(p95_latency < Duration::from_millis(20), "P95 latency too high: {:?}", p95_latency);
    assert!(p99_latency < Duration::from_millis(50), "P99 latency too high: {:?}", p99_latency);
}

#[tokio::test]
async fn test_throughput_under_load() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing throughput under load...");
    
    let num_concurrent_tasks = 10;
    let orders_per_task = 1000;
    let total_orders = num_concurrent_tasks * orders_per_task;
    
    let start = Instant::now();
    
    // Spawn concurrent tasks
    let mut tasks = Vec::new();
    for task_id in 0..num_concurrent_tasks {
        let engine = matching_engine.clone();
        let task = tokio::spawn(async move {
            for i in 0..orders_per_task {
                let order = create_test_order(
                    format!("market_{}", (task_id + i) % 5), // 5 markets
                    if (task_id + i) % 2 == 0 { OrderSide::Buy } else { OrderSide::Sell },
                    4000 + ((task_id * 1000 + i) % 2000) as u64, // Price range 4000-6000
                    1_000_000 + (i % 1000) as u128 * 1000, // Varying sizes
                );
                
                engine.submit_order(order).await.unwrap();
            }
        });
        tasks.push(task);
    }
    
    // Wait for all tasks to complete
    for task in tasks {
        task.await.unwrap();
    }
    
    let total_time = start.elapsed();
    let throughput = total_orders as f64 / total_time.as_secs_f64();
    
    println!("Throughput Test Results:");
    println!("  Total orders: {}", total_orders);
    println!("  Total time: {:?}", total_time);
    println!("  Throughput: {:.2} orders/second", throughput);
    
    // Performance assertion
    assert!(throughput > 1000.0, "Throughput too low: {:.2} orders/second", throughput);
}

#[tokio::test]
async fn test_order_matching_accuracy() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing order matching accuracy...");
    
    let market_id = "accuracy_test_market".to_string();
    
    // Submit sell orders at different prices
    let sell_orders = vec![
        (5000u64, 1_000_000u128), // $0.50, 1 token
        (5500u64, 2_000_000u128), // $0.55, 2 tokens  
        (6000u64, 3_000_000u128), // $0.60, 3 tokens
        (6500u64, 1_500_000u128), // $0.65, 1.5 tokens
    ];
    
    for (price, size) in &sell_orders {
        let order = create_test_order(
            market_id.clone(),
            OrderSide::Sell,
            *price,
            *size,
        );
        matching_engine.submit_order(order).await.unwrap();
    }
    
    // Submit buy order that should match optimally
    let buy_order = create_test_order(
        market_id.clone(),
        OrderSide::Buy,
        6200, // Willing to pay up to $0.62
        4_000_000, // Want 4 tokens
    );
    
    let trades = matching_engine.submit_order(buy_order).await.unwrap();
    
    println!("Matching Results:");
    println!("  Trades generated: {}", trades.len());
    
    let mut total_filled = 0u128;
    let mut total_cost = 0u128;
    
    for trade in &trades {
        println!("  Trade: {} tokens @ {} bps", trade.size, trade.price);
        total_filled += trade.size;
        total_cost += trade.size * trade.price as u128 / 10000; // Convert from basis points
    }
    
    println!("  Total filled: {} tokens", total_filled);
    println!("  Average price: {:.2} bps", total_cost as f64 * 10000.0 / total_filled as f64);
    
    // Verify matching accuracy
    assert_eq!(trades.len(), 3, "Should generate 3 trades");
    assert_eq!(trades[0].price, 5000, "First trade should be at best price");
    assert_eq!(trades[0].size, 1_000_000, "First trade should fill entire level");
    assert_eq!(trades[1].price, 5500, "Second trade should be at next best price");
    assert_eq!(trades[1].size, 2_000_000, "Second trade should fill entire level");
    assert_eq!(trades[2].price, 6000, "Third trade should be at next price");
    assert_eq!(trades[2].size, 1_000_000, "Third trade should fill partial amount");
    
    // Should have filled 4 tokens total
    assert_eq!(total_filled, 4_000_000, "Should fill exactly the requested amount");
}

#[tokio::test]
async fn test_market_order_execution() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing market order execution...");
    
    let market_id = "market_order_test".to_string();
    
    // Set up orderbook with liquidity
    let liquidity_orders = vec![
        (OrderSide::Sell, 5000u64, 1_000_000u128),
        (OrderSide::Sell, 5100u64, 2_000_000u128),
        (OrderSide::Sell, 5200u64, 3_000_000u128),
        (OrderSide::Buy, 4900u64, 2_000_000u128),
        (OrderSide::Buy, 4800u64, 3_000_000u128),
    ];
    
    for (side, price, size) in liquidity_orders {
        let order = create_test_order(market_id.clone(), side, price, size);
        matching_engine.submit_order(order).await.unwrap();
    }
    
    // Test market buy order
    let market_buy = Order {
        order_id: Uuid::new_v4(),
        market_id: market_id.clone(),
        condition_id: "test_condition".to_string(),
        user_account: "market_buyer.testnet".to_string(),
        outcome: 1,
        side: OrderSide::Buy,
        order_type: OrderType::Market, // Market order
        price: 0, // Price doesn't matter for market orders
        original_size: 4_000_000, // Want 4 tokens
        remaining_size: 4_000_000,
        filled_size: 0,
        status: OrderStatus::Pending,
        created_at: Utc::now(),
        expires_at: None,
        solver_account: "solver.testnet".to_string(),
    };
    
    let trades = matching_engine.submit_order(market_buy).await.unwrap();
    
    println!("Market Order Results:");
    println!("  Trades: {}", trades.len());
    
    for trade in &trades {
        println!("  Filled {} @ {}", trade.size, trade.price);
    }
    
    // Verify market order behavior
    assert!(!trades.is_empty(), "Market order should generate trades");
    
    // Should fill against best available prices
    assert_eq!(trades[0].price, 5000, "Should fill at best ask first");
    if trades.len() > 1 {
        assert_eq!(trades[1].price, 5100, "Should fill at next best ask");
    }
}

#[tokio::test]
async fn test_limit_order_behavior() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing limit order behavior...");
    
    let market_id = "limit_order_test".to_string();
    
    // Submit ask at 5500
    let ask_order = create_test_order(
        market_id.clone(),
        OrderSide::Sell,
        5500,
        2_000_000,
    );
    matching_engine.submit_order(ask_order).await.unwrap();
    
    // Submit bid at 5300 (should not match)
    let low_bid = create_test_order(
        market_id.clone(),
        OrderSide::Buy,
        5300,
        1_000_000,
    );
    let trades = matching_engine.submit_order(low_bid).await.unwrap();
    assert!(trades.is_empty(), "Bid below ask should not match");
    
    // Submit bid at 5500 (should match)
    let matching_bid = create_test_order(
        market_id.clone(),
        OrderSide::Buy,
        5500,
        1_500_000,
    );
    let trades = matching_engine.submit_order(matching_bid).await.unwrap();
    assert_eq!(trades.len(), 1, "Matching bid should generate one trade");
    assert_eq!(trades[0].size, 1_500_000, "Should fill requested amount");
    assert_eq!(trades[0].price, 5500, "Should trade at maker price");
    
    // Verify remaining liquidity
    let snapshot = matching_engine
        .get_orderbook_snapshot(&market_id, 1)
        .await
        .unwrap()
        .unwrap();
    
    assert_eq!(snapshot.asks.len(), 1, "Should have one remaining ask");
    assert_eq!(snapshot.asks[0].size, 500_000, "Ask should have remaining size");
    assert_eq!(snapshot.bids.len(), 1, "Should have one bid from earlier");
}

#[tokio::test]
async fn test_concurrent_order_processing() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing concurrent order processing...");
    
    let market_id = "concurrency_test".to_string();
    let num_concurrent_orders = 100;
    
    // Submit orders concurrently
    let mut tasks = Vec::new();
    
    for i in 0..num_concurrent_orders {
        let engine = matching_engine.clone();
        let market = market_id.clone();
        
        let task = tokio::spawn(async move {
            let order = create_test_order(
                market,
                if i % 2 == 0 { OrderSide::Buy } else { OrderSide::Sell },
                5000 + (i % 100) as u64, // Slightly different prices
                1_000_000 + (i % 1000) as u128 * 100,
            );
            
            engine.submit_order(order).await
        });
        
        tasks.push(task);
    }
    
    // Wait for all orders to complete
    let mut total_trades = 0;
    let mut successful_orders = 0;
    
    for task in tasks {
        match task.await.unwrap() {
            Ok(trades) => {
                successful_orders += 1;
                total_trades += trades.len();
            }
            Err(e) => {
                println!("Order failed: {}", e);
            }
        }
    }
    
    println!("Concurrency Test Results:");
    println!("  Orders submitted: {}", num_concurrent_orders);
    println!("  Successful orders: {}", successful_orders);
    println!("  Total trades generated: {}", total_trades);
    
    // Verify no orders were lost
    assert_eq!(successful_orders, num_concurrent_orders, "All orders should succeed");
    
    // Check final orderbook state
    let snapshot = matching_engine
        .get_orderbook_snapshot(&market_id, 1)
        .await
        .unwrap()
        .unwrap();
    
    println!("  Final orderbook: {} bids, {} asks", 
        snapshot.bids.len(), snapshot.asks.len());
    
    // Should have orders remaining (not all should match)
    assert!(snapshot.bids.len() > 0 || snapshot.asks.len() > 0, 
        "Should have remaining orders in book");
}

#[tokio::test]
async fn test_price_time_priority() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing price-time priority...");
    
    let market_id = "priority_test".to_string();
    
    // Submit orders in specific sequence to test priority
    let orders = vec![
        (OrderSide::Sell, 5500u64, 1_000_000u128, "seller1"),
        (OrderSide::Sell, 5400u64, 1_000_000u128, "seller2"), // Better price
        (OrderSide::Sell, 5500u64, 1_000_000u128, "seller3"), // Same price as seller1, later time
        (OrderSide::Sell, 5400u64, 1_000_000u128, "seller4"), // Same price as seller2, later time
    ];
    
    for (side, price, size, account) in orders {
        let mut order = create_test_order(market_id.clone(), side, price, size);
        order.user_account = format!("{}.testnet", account);
        matching_engine.submit_order(order).await.unwrap();
        
        // Small delay to ensure time ordering
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    
    // Submit buy order that should match in price-time priority
    let buy_order = create_test_order(
        market_id.clone(),
        OrderSide::Buy,
        5600, // High enough to match all
        3_500_000, // Want 3.5 tokens
    );
    
    let trades = matching_engine.submit_order(buy_order).await.unwrap();
    
    println!("Priority Test Results:");
    for (i, trade) in trades.iter().enumerate() {
        println!("  Trade {}: {} @ {} with {}", 
            i + 1, trade.size, trade.price, trade.maker_account);
    }
    
    // Verify priority: best price first, then time priority within same price
    assert_eq!(trades.len(), 4, "Should generate 4 trades");
    
    // First two trades should be at 5400 (best price) - full fills
    assert_eq!(trades[0].price, 5400);
    assert_eq!(trades[0].maker_account, "seller2.testnet"); // First at this price
    assert_eq!(trades[0].size, 1_000_000);
    
    assert_eq!(trades[1].price, 5400);
    assert_eq!(trades[1].maker_account, "seller4.testnet"); // Second at this price  
    assert_eq!(trades[1].size, 1_000_000);
    
    // Third trade should be at 5500 - full fill
    assert_eq!(trades[2].price, 5500);
    assert_eq!(trades[2].maker_account, "seller1.testnet"); // First at this price
    assert_eq!(trades[2].size, 1_000_000);
    
    // Fourth trade should be at 5500 - partial fill (only 500k remaining)
    assert_eq!(trades[3].price, 5500);
    assert_eq!(trades[3].maker_account, "seller3.testnet"); // Second at this price
    assert_eq!(trades[3].size, 500_000);
    
    // Verify total matched amount equals what buyer wanted
    let total_matched: u128 = trades.iter().map(|t| t.size).sum();
    assert_eq!(total_matched, 3_500_000, "Total matched should equal buy order size");
}

#[tokio::test] 
async fn test_order_cancellation_under_load() {
    let matching_engine = setup_test_matching_engine().await;
    
    println!("Testing order cancellation under load...");
    
    let market_id = "cancellation_test".to_string();
    let num_orders = 1000;
    
    // Submit many orders
    let mut order_ids = Vec::new();
    for i in 0..num_orders {
        let order = create_test_order(
            market_id.clone(),
            if i % 2 == 0 { OrderSide::Buy } else { OrderSide::Sell },
            5000 + (i % 200) as u64,
            1_000_000,
        );
        let order_id = order.order_id;
        order_ids.push(order_id);
        
        matching_engine.submit_order(order).await.unwrap();
    }
    
    // Cancel orders concurrently
    let start = Instant::now();
    let mut cancel_tasks = Vec::new();
    
    // Cancel every other order
    for (i, order_id) in order_ids.iter().enumerate() {
        if i % 2 == 0 {
            let engine = matching_engine.clone();
            let id = *order_id;
            
            let task = tokio::spawn(async move {
                engine.cancel_order(id, "test_user.testnet").await
            });
            
            cancel_tasks.push(task);
        }
    }
    
    // Wait for all cancellations
    let mut successful_cancellations = 0;
    for task in cancel_tasks {
        match task.await.unwrap() {
            Ok(true) => successful_cancellations += 1,
            Ok(false) => {}, // Order might have been filled already
            Err(_) => {},   // Order might not exist anymore
        }
    }
    
    let cancel_time = start.elapsed();
    
    println!("Cancellation Test Results:");
    println!("  Orders submitted: {}", num_orders);
    println!("  Cancellation attempts: {}", num_orders / 2);
    println!("  Successful cancellations: {}", successful_cancellations);
    println!("  Cancellation time: {:?}", cancel_time);
    
    // Performance check
    assert!(cancel_time < Duration::from_secs(5), "Cancellations took too long");
}

// Helper functions

async fn setup_test_matching_engine() -> Arc<MatchingEngine> {
    // Use in-memory database for tests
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