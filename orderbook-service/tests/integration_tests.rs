// Integration tests for the complete orderbook system

use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;
use chrono::Utc;

use orderbook_service::matching::MatchingEngine;
use orderbook_service::storage::Database;
use orderbook_service::near_client::NearClient;
use orderbook_service::types::{
    Order, OrderSide, OrderType, OrderStatus, SubmitOrderRequest
};

#[tokio::test]
async fn test_end_to_end_order_flow() {
    let app_state = setup_test_app().await;
    
    println!("Testing end-to-end order flow...");
    
    let market_id = "e2e_test_market".to_string();
    
    // Step 1: Submit sell order via API
    let sell_request = SubmitOrderRequest {
        market_id: market_id.clone(),
        user_account: "seller.testnet".to_string(),
        solver_account: "solver.testnet".to_string(),
        outcome: 1,
        side: OrderSide::Sell,
        order_type: OrderType::Limit,
        price: Some(5500),
        size: 5_000_000,
        expires_at: None,
    };
    
    let sell_response = submit_order_via_api(&app_state, sell_request).await;
    assert_eq!(sell_response.status, "pending");
    assert!(sell_response.matches.is_empty());
    
    // Step 2: Submit buy order that should match
    let buy_request = SubmitOrderRequest {
        market_id: market_id.clone(),
        user_account: "buyer.testnet".to_string(),
        solver_account: "solver.testnet".to_string(),
        outcome: 1,
        side: OrderSide::Buy,
        order_type: OrderType::Limit,
        price: Some(5600), // Higher than sell price
        size: 3_000_000,
        expires_at: None,
    };
    
    let buy_response = submit_order_via_api(&app_state, buy_request).await;
    assert_eq!(buy_response.status, "partially_filled");
    assert_eq!(buy_response.matches.len(), 1);
    assert_eq!(buy_response.matches[0].size, 3_000_000);
    assert_eq!(buy_response.matches[0].price, 5500); // Filled at maker's price
    
    // Step 3: Check orderbook state via API
    let orderbook = get_orderbook_via_api(&app_state, &market_id, 1).await;
    assert_eq!(orderbook.asks.len(), 1);
    assert_eq!(orderbook.asks[0].size, 2_000_000); // Remaining from sell order
    assert_eq!(orderbook.bids.len(), 0); // Buy order fully filled
    
    // Step 4: Wait for settlement
    tokio::time::sleep(Duration::from_secs(6)).await;
    
    // Step 5: Verify settlement in database
    let trades = app_state.database.get_trades_for_market(&market_id).await.unwrap();
    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].settlement_status, orderbook_service::types::SettlementStatus::Settled);
    
    println!("End-to-end flow completed successfully");
}

#[tokio::test]
async fn test_market_order_immediate_execution() {
    let app_state = setup_test_app().await;
    
    println!("Testing market order immediate execution...");
    
    let market_id = "market_order_test".to_string();
    
    // Set up liquidity
    let liquidity_orders = vec![
        (5000u64, 2_000_000u128),
        (5100u64, 3_000_000u128),
        (5200u64, 1_000_000u128),
    ];
    
    for (price, size) in liquidity_orders {
        let request = SubmitOrderRequest {
            market_id: market_id.clone(),
            user_account: format!("liquidity_provider_{}.testnet", price),
            solver_account: "solver.testnet".to_string(),
            outcome: 1,
            side: OrderSide::Sell,
            order_type: OrderType::Limit,
            price: Some(price),
            size,
            expires_at: None,
        };
        
        submit_order_via_api(&app_state, request).await;
    }
    
    // Submit market buy order
    let market_request = SubmitOrderRequest {
        market_id: market_id.clone(),
        user_account: "market_buyer.testnet".to_string(),
        solver_account: "solver.testnet".to_string(),
        outcome: 1,
        side: OrderSide::Buy,
        order_type: OrderType::Market,
        price: None, // Market orders don't specify price
        size: 4_500_000, // Should consume most liquidity
        expires_at: None,
    };
    
    let response = submit_order_via_api(&app_state, market_request).await;
    
    println!("Market order results:");
    println!("  Matches: {}", response.matches.len());
    
    let mut total_filled = 0u128;
    for (i, trade_match) in response.matches.iter().enumerate() {
        total_filled += trade_match.size;
        println!("  Match {}: {} @ {}", i + 1, trade_match.size, trade_match.price);
    }
    
    // Verify market order execution
    assert_eq!(response.matches.len(), 2, "Should match against needed liquidity levels");
    assert_eq!(total_filled, 4_500_000, "Should fill requested amount");
    
    // Verify price improvement (filled at available prices)
    assert_eq!(response.matches[0].price, 5000, "First fill at best price");
    assert_eq!(response.matches[0].size, 2_000_000, "First fill full amount");
    assert_eq!(response.matches[1].price, 5100, "Second fill at next price");
    assert_eq!(response.matches[1].size, 2_500_000, "Second fill partial amount");
    
    // Verify no third match needed since order is fully filled
    // (1M @ 5200 should remain in orderbook)
}

#[tokio::test]
async fn test_high_volume_stress() {
    let app_state = setup_test_app().await;
    
    println!("Testing high volume stress...");
    
    let market_id = "stress_test_market".to_string();
    let num_orders = 1000;
    let concurrent_batches = 10;
    let orders_per_batch = num_orders / concurrent_batches;
    
    let start = Instant::now();
    
    // Submit orders in concurrent batches
    let mut batch_tasks = Vec::new();
    
    for batch in 0..concurrent_batches {
        let app_clone = app_state.clone();
        let market = market_id.clone();
        
        let task = tokio::spawn(async move {
            let mut batch_results = Vec::new();
            
            for i in 0..orders_per_batch {
                let order_num = batch * orders_per_batch + i;
                let request = SubmitOrderRequest {
                    market_id: market.clone(),
                    user_account: format!("user_{}.testnet", order_num),
                    solver_account: "solver.testnet".to_string(),
                    outcome: 1,
                    side: if order_num % 2 == 0 { OrderSide::Buy } else { OrderSide::Sell },
                    order_type: OrderType::Limit,
                    price: Some(5000 + (order_num % 100) as u64),
                    size: 1_000_000 + (order_num % 1000) as u128 * 1000,
                    expires_at: None,
                };
                
                let result = submit_order_via_api(&app_clone, request).await;
                batch_results.push(result);
            }
            
            batch_results
        });
        
        batch_tasks.push(task);
    }
    
    // Collect all results
    let mut all_results = Vec::new();
    for task in batch_tasks {
        let batch_results = task.await.unwrap();
        all_results.extend(batch_results);
    }
    
    let submission_time = start.elapsed();
    let throughput = num_orders as f64 / submission_time.as_secs_f64();
    
    // Analyze results
    let mut successful_orders = 0;
    let mut total_matches = 0;
    
    for result in all_results {
        successful_orders += 1;
        total_matches += result.matches.len();
    }
    
    println!("High Volume Stress Results:");
    println!("  Orders submitted: {}", num_orders);
    println!("  Successful orders: {}", successful_orders);
    println!("  Total matches: {}", total_matches);
    println!("  Submission time: {:?}", submission_time);
    println!("  Throughput: {:.2} orders/second", throughput);
    
    // Performance requirements
    assert_eq!(successful_orders, num_orders, "All orders should succeed");
    assert!(throughput > 500.0, "Stress test throughput too low: {:.2}", throughput);
    
    // Wait for settlement
    tokio::time::sleep(Duration::from_secs(10)).await;
    
    // Check final state
    let final_orderbook = get_orderbook_via_api(&app_state, &market_id, 1).await;
    println!("  Final orderbook: {} bids, {} asks", 
        final_orderbook.bids.len(), final_orderbook.asks.len());
}

#[tokio::test]
async fn test_price_discovery_accuracy() {
    let app_state = setup_test_app().await;
    
    println!("Testing price discovery accuracy...");
    
    let market_id = "price_discovery_test".to_string();
    
    // Submit orders to establish price levels
    let orders = vec![
        // Bids (buy orders)
        (OrderSide::Buy, 4900u64, 1_000_000u128),
        (OrderSide::Buy, 4950u64, 2_000_000u128),
        (OrderSide::Buy, 5000u64, 1_500_000u128),
        // Asks (sell orders)
        (OrderSide::Sell, 5100u64, 1_200_000u128),
        (OrderSide::Sell, 5150u64, 2_500_000u128),
        (OrderSide::Sell, 5200u64, 1_800_000u128),
    ];
    
    for (side, price, size) in orders {
        let request = SubmitOrderRequest {
            market_id: market_id.clone(),
            user_account: format!("trader_{}_{}.testnet", 
                if matches!(side, OrderSide::Buy) { "bid" } else { "ask" }, price),
            solver_account: "solver.testnet".to_string(),
            outcome: 1,
            side,
            order_type: OrderType::Limit,
            price: Some(price),
            size,
            expires_at: None,
        };
        
        submit_order_via_api(&app_state, request).await;
    }
    
    // Get market price
    let market_price = get_market_price_via_api(&app_state, &market_id, 1).await;
    
    println!("Price Discovery Results:");
    println!("  Best bid: {:?}", market_price.bid);
    println!("  Best ask: {:?}", market_price.ask);
    println!("  Mid price: {:?}", market_price.mid);
    println!("  Spread: {} bps", 
        market_price.ask.unwrap_or(0) - market_price.bid.unwrap_or(0));
    
    // Verify price discovery
    assert_eq!(market_price.bid, Some(5000), "Best bid should be 5000");
    assert_eq!(market_price.ask, Some(5100), "Best ask should be 5100");
    assert_eq!(market_price.mid, Some(5050), "Mid price should be 5050");
    
    // Test price improvement with aggressive order
    let aggressive_buy = SubmitOrderRequest {
        market_id: market_id.clone(),
        user_account: "aggressive_buyer.testnet".to_string(),
        solver_account: "solver.testnet".to_string(),
        outcome: 1,
        side: OrderSide::Buy,
        order_type: OrderType::Limit,
        price: Some(5120), // Above best ask
        size: 2_000_000,
        expires_at: None,
    };
    
    let response = submit_order_via_api(&app_state, aggressive_buy).await;
    
    // Should match against asks
    assert!(!response.matches.is_empty(), "Aggressive order should match");
    assert_eq!(response.matches[0].price, 5100, "Should match at best ask price");
    
    // Check updated market price
    let updated_price = get_market_price_via_api(&app_state, &market_id, 1).await;
    println!("  Updated best ask: {:?}", updated_price.ask);
    
    // Best ask should have moved up since some liquidity was consumed
    assert!(updated_price.ask.unwrap_or(0) >= 5100, "Ask should be same or higher after fill");
}

#[tokio::test] 
async fn test_settlement_integration() {
    let app_state = setup_test_app().await;
    
    println!("Testing settlement integration...");
    
    let market_id = "settlement_test".to_string();
    
    // Submit orders that will generate different trade types
    let orders = vec![
        // Standard limit order trades
        (OrderSide::Sell, 5500u64, 2_000_000u128, "limit_seller"),
        (OrderSide::Buy, 5500u64, 1_500_000u128, "limit_buyer"),
        
        // Orders that would trigger minting/burning in a real system
        (OrderSide::Buy, 5600u64, 3_000_000u128, "minting_buyer"),
        (OrderSide::Sell, 5400u64, 2_500_000u128, "burning_seller"),
    ];
    
    let mut trade_ids = Vec::new();
    
    for (side, price, size, label) in orders {
        let request = SubmitOrderRequest {
            market_id: market_id.clone(),
            user_account: format!("{}.testnet", label),
            solver_account: "solver.testnet".to_string(),
            outcome: 1,
            side,
            order_type: OrderType::Limit,
            price: Some(price),
            size,
            expires_at: None,
        };
        
        let response = submit_order_via_api(&app_state, request).await;
        
        for trade_match in response.matches {
            trade_ids.push(trade_match.trade_id);
        }
    }
    
    println!("Generated {} trades for settlement", trade_ids.len());
    
    // Wait for settlement process
    tokio::time::sleep(Duration::from_secs(8)).await;
    
    // Check settlement status
    let mut settled_count = 0;
    let mut failed_count = 0;
    
    for trade_id in trade_ids {
        match app_state.database.get_trade_settlement_status(trade_id).await.unwrap() {
            orderbook_service::types::SettlementStatus::Settled => settled_count += 1,
            orderbook_service::types::SettlementStatus::Failed => failed_count += 1,
            _ => {}, // Still pending
        }
    }
    
    println!("Settlement Integration Results:");
    println!("  Settled trades: {}", settled_count);
    println!("  Failed trades: {}", failed_count);
    
    // Verify settlement success
    assert!(settled_count > 0, "Some trades should be settled");
    assert_eq!(failed_count, 0, "No trades should fail in test environment");
    
    // Check NEAR client interaction
    let near_calls = app_state.near_client.get_call_count().await;
    println!("  NEAR contract calls: {}", near_calls);
    assert!(near_calls > 0, "Should have made NEAR contract calls");
}

// Helper functions for integration tests

#[derive(Clone)]
struct TestAppState {
    matching_engine: Arc<MatchingEngine>,
    database: Arc<Database>,
    near_client: Arc<NearClient>,
}

async fn setup_test_app() -> TestAppState {
    let database = Arc::new(Database::new_test().await.unwrap());
    let near_client = Arc::new(NearClient::new_test().await.unwrap());
    let matching_engine = Arc::new(
        MatchingEngine::new(database.clone(), near_client.clone()).await.unwrap()
    );
    
    // Start matching engine background task
    let engine_clone = matching_engine.clone();
    tokio::spawn(async move {
        engine_clone.run().await.unwrap();
    });
    
    TestAppState {
        matching_engine,
        database,
        near_client,
    }
}

async fn submit_order_via_api(
    app_state: &TestAppState,
    request: SubmitOrderRequest,
) -> orderbook_service::types::SubmitOrderResponse {
    // Simulate API call by calling matching engine directly
    let order = Order {
        order_id: Uuid::new_v4(),
        market_id: request.market_id,
        condition_id: "test_condition".to_string(),
        user_account: request.user_account,
        outcome: request.outcome,
        side: request.side,
        order_type: request.order_type,
        price: request.price.unwrap_or(0),
        original_size: request.size,
        remaining_size: request.size,
        filled_size: 0,
        status: OrderStatus::Pending,
        created_at: Utc::now(),
        expires_at: request.expires_at,
        solver_account: request.solver_account,
    };
    
    let trades = app_state.matching_engine.submit_order(order.clone()).await.unwrap();
    
    let matches: Vec<orderbook_service::types::TradeMatch> = trades.iter().map(|trade| {
        orderbook_service::types::TradeMatch {
            trade_id: trade.trade_id,
            counterparty: if trade.maker_account == order.user_account {
                trade.taker_account.clone()
            } else {
                trade.maker_account.clone()
            },
            price: trade.price,
            size: trade.size,
            settlement_pending: true,
        }
    }).collect();
    
    orderbook_service::types::SubmitOrderResponse {
        order_id: order.order_id,
        status: if matches.is_empty() { "pending".to_string() } else { "partially_filled".to_string() },
        message: format!("Order submitted with {} matches", matches.len()),
        matches,
    }
}

async fn get_orderbook_via_api(
    app_state: &TestAppState,
    market_id: &str,
    outcome: u8,
) -> orderbook_service::types::OrderbookSnapshot {
    app_state.matching_engine
        .get_orderbook_snapshot(market_id, outcome)
        .await
        .unwrap()
        .unwrap()
}

async fn get_market_price_via_api(
    app_state: &TestAppState,
    market_id: &str,
    outcome: u8,
) -> orderbook_service::types::MarketPrice {
    app_state.matching_engine
        .get_market_price(market_id, outcome)
        .await
        .unwrap()
        .unwrap()
}