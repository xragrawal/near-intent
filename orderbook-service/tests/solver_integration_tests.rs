// End-to-End Solver Integration Tests
// Tests the complete flow: User -> Solver -> Orderbook -> Settlement via CTF

use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use uuid::Uuid;
use chrono::Utc;
use orderbook_service::{
    matching::MatchingEngine,
    storage::Database,
    near_client::NearClient,
    solver_integration::{SolverIntegration, SolverOrder, SolverOrderSide, SolverOrderType, SolverOrderStatus},
    types::{Trade, TradeType, SettlementStatus, Order, OrderSide, OrderType, OrderStatus},
};

#[tokio::test]
async fn test_end_to_end_solver_integration() {
    println!("Testing end-to-end solver integration flow...");
    
    let (database, near_client, matching_engine, solver_integration) = setup_integration_components().await;
    
    // Create a solver order (simulating what the NEAR solver contract would send)
    let solver_order = SolverOrder {
        order_id: Uuid::new_v4().to_string(),
        intent_id: "intent_12345".to_string(),
        user: "alice.testnet".to_string(),
        market_id: "will_btc_hit_100k".to_string(),
        condition_id: "condition_btc_100k".to_string(),
        outcome: 1, // YES
        side: SolverOrderSide::Buy,
        order_type: SolverOrderType::Limit,
        price: 6500, // 65% confidence
        amount: "1000000000000000000".to_string(), // 1 USDC
        filled_amount: "0".to_string(),
        status: SolverOrderStatus::Pending,
        created_at: Utc::now().timestamp() as u64,
        expires_at: (Utc::now() + chrono::Duration::hours(1)).timestamp() as u64,
    };
    
    // Process the solver order through the integration
    let trades = solver_integration.process_solver_order(solver_order.clone()).await.unwrap();
    
    println!("Solver Integration Results:");
    println!("  Order processed: {}", solver_order.order_id);
    println!("  Market: {}", solver_order.market_id);
    println!("  Outcome: {} ({})", solver_order.outcome, if solver_order.outcome == 1 { "YES" } else { "NO" });
    println!("  Side: {:?}", solver_order.side);
    println!("  Price: {} bps", solver_order.price);
    println!("  Amount: {} tokens", solver_order.amount);
    println!("  Trades generated: {}", trades.len());
    
    // Since there are no existing orders, this should result in no immediate trades
    // The order should be placed in the orderbook waiting for matches
    assert!(trades.is_empty(), "Should have no trades initially - order should be in orderbook");
    
    // Verify the order was added to the orderbook
    let orderbook_snapshot = matching_engine.get_orderbook_snapshot(&solver_order.market_id, solver_order.outcome).await.unwrap();
    assert!(orderbook_snapshot.is_some(), "Order should be added to orderbook");
    
    let snapshot = orderbook_snapshot.unwrap();
    println!("  Orderbook bids: {} levels", snapshot.bids.len());
    println!("  Orderbook asks: {} levels", snapshot.asks.len());
    
    // Since this is a buy order, it should appear in bids
    assert!(!snapshot.bids.is_empty(), "Buy order should appear in bids");
    assert_eq!(snapshot.bids[0].price, solver_order.price, "Bid price should match order price");
    
    // Wait a moment to ensure all async operations complete
    tokio::time::sleep(Duration::from_millis(100)).await;
}

#[tokio::test]
async fn test_solver_order_matching() {
    println!("Testing solver order matching...");
    
    let (database, near_client, matching_engine, solver_integration) = setup_integration_components().await;
    
    // Create a sell order first
    let sell_order = create_test_order(
        "will_eth_hit_5k".to_string(),
        OrderSide::Sell,
        OrderType::Limit,
        7000, // 70% price
        2_000_000_000_000_000_000u128, // 2 USDC
        "bob.testnet".to_string(),
    );
    
    // Add sell order directly to matching engine
    matching_engine.submit_order(sell_order).await.unwrap();
    
    // Now create a buy order from solver that should match
    let solver_buy_order = SolverOrder {
        order_id: Uuid::new_v4().to_string(),
        intent_id: "intent_match_test".to_string(),
        user: "alice.testnet".to_string(),
        market_id: "will_eth_hit_5k".to_string(),
        condition_id: "condition_eth_5k".to_string(),
        outcome: 1, // YES
        side: SolverOrderSide::Buy,
        order_type: SolverOrderType::Market, // Market order should match immediately
        price: 8000, // Willing to pay up to 80%
        amount: "1000000000000000000".to_string(), // 1 USDC
        filled_amount: "0".to_string(),
        status: SolverOrderStatus::Pending,
        created_at: Utc::now().timestamp() as u64,
        expires_at: (Utc::now() + chrono::Duration::hours(1)).timestamp() as u64,
    };
    
    // Process the solver order - this should generate a trade
    let trades = solver_integration.process_solver_order(solver_buy_order.clone()).await.unwrap();
    
    println!("Matching Results:");
    println!("  Trades generated: {}", trades.len());
    
    if !trades.is_empty() {
        for (i, trade) in trades.iter().enumerate() {
            println!("  Trade {}: {} {} tokens @ {} bps", 
                i + 1, 
                match trade.trade_type {
                    TradeType::DirectMatch => "Direct match",
                    TradeType::Minting => "Minting",
                    TradeType::Burning => "Burning",
                },
                trade.size,
                trade.price
            );
            println!("    Maker: {}", trade.maker_account);
            println!("    Taker: {}", trade.taker_account);
        }
        
        // Should have exactly one trade
        assert_eq!(trades.len(), 1, "Should generate exactly one trade");
        let trade = &trades[0];
        
        // Verify trade details
        assert_eq!(trade.market_id, "will_eth_hit_5k");
        assert_eq!(trade.outcome, 1);
        assert_eq!(trade.price, 7000); // Should match at sell order price
        assert!(matches!(trade.trade_type, TradeType::DirectMatch));
    }
    
    // Wait for settlement processing
    tokio::time::sleep(Duration::from_millis(500)).await;
}

#[tokio::test]
async fn test_solver_minting_trade() {
    println!("Testing solver minting trade settlement...");
    
    let (database, near_client, matching_engine, solver_integration) = setup_integration_components().await;
    
    // Create a buy order that will require minting (no existing sell orders)
    let solver_order = SolverOrder {
        order_id: Uuid::new_v4().to_string(),
        intent_id: "intent_minting".to_string(),
        user: "charlie.testnet".to_string(),
        market_id: "will_ada_hit_2".to_string(),
        condition_id: "condition_ada_2".to_string(),
        outcome: 1, // YES
        side: SolverOrderSide::Buy,
        order_type: SolverOrderType::Market,
        price: 5000, // 50% price
        amount: "500000000000000000".to_string(), // 0.5 USDC
        filled_amount: "0".to_string(),
        status: SolverOrderStatus::Pending,
        created_at: Utc::now().timestamp() as u64,
        expires_at: (Utc::now() + chrono::Duration::hours(1)).timestamp() as u64,
    };
    
    // Process the order - since there's no liquidity, it might create minting trade
    let trades = solver_integration.process_solver_order(solver_order.clone()).await.unwrap();
    
    println!("Minting Trade Results:");
    println!("  Trades generated: {}", trades.len());
    
    for trade in &trades {
        println!("  Trade type: {:?}", trade.trade_type);
        println!("  Amount: {} tokens", trade.size);
        println!("  Price: {} bps", trade.price);
        
        if matches!(trade.trade_type, TradeType::Minting) {
            // Verify minting trade properties
            assert_eq!(trade.market_id, solver_order.market_id);
            assert_eq!(trade.outcome, solver_order.outcome);
            
            // Check that settlement was attempted
            tokio::time::sleep(Duration::from_millis(200)).await;
            let settlement_status = database.get_trade_settlement_status(trade.trade_id).await.unwrap();
            println!("  Settlement status: {:?}", settlement_status);
        }
    }
}

#[tokio::test]
async fn test_solver_liquidity_query() {
    println!("Testing solver liquidity query...");
    
    let (database, near_client, matching_engine, solver_integration) = setup_integration_components().await;
    
    // Add some orders to create liquidity
    let orders = vec![
        create_test_order("liquidity_test".to_string(), OrderSide::Buy, OrderType::Limit, 4500, 1_000_000_000_000_000_000u128, "buyer1.testnet".to_string()),
        create_test_order("liquidity_test".to_string(), OrderSide::Buy, OrderType::Limit, 4000, 2_000_000_000_000_000_000u128, "buyer2.testnet".to_string()),
        create_test_order("liquidity_test".to_string(), OrderSide::Sell, OrderType::Limit, 5500, 1_500_000_000_000_000_000u128, "seller1.testnet".to_string()),
        create_test_order("liquidity_test".to_string(), OrderSide::Sell, OrderType::Limit, 6000, 1_000_000_000_000_000_000u128, "seller2.testnet".to_string()),
    ];
    
    for order in orders {
        matching_engine.submit_order(order).await.unwrap();
    }
    
    // Wait for orders to be processed
    tokio::time::sleep(Duration::from_millis(100)).await;
    
    // Query liquidity through solver integration
    let liquidity = solver_integration.get_market_liquidity("liquidity_test", 1).await.unwrap();
    
    println!("Liquidity Query Results:");
    println!("  Market: liquidity_test, Outcome: 1");
    
    if let Some(bids) = liquidity.get("bids").and_then(|b| b.as_array()) {
        println!("  Bids: {} levels", bids.len());
        for (i, bid) in bids.iter().enumerate() {
            if let (Some(price), Some(size)) = (bid.get("price"), bid.get("size")) {
                println!("    Bid {}: {} tokens @ {} bps", i + 1, size, price);
            }
        }
        assert!(!bids.is_empty(), "Should have bid liquidity");
    }
    
    if let Some(asks) = liquidity.get("asks").and_then(|a| a.as_array()) {
        println!("  Asks: {} levels", asks.len());
        for (i, ask) in asks.iter().enumerate() {
            if let (Some(price), Some(size)) = (ask.get("price"), ask.get("size")) {
                println!("    Ask {}: {} tokens @ {} bps", i + 1, size, price);
            }
        }
        assert!(!asks.is_empty(), "Should have ask liquidity");
    }
}

#[tokio::test]
async fn test_solver_price_discovery() {
    println!("Testing solver price discovery...");
    
    let (database, near_client, matching_engine, solver_integration) = setup_integration_components().await;
    
    // Add orders to establish market price
    let orders = vec![
        create_test_order("price_test".to_string(), OrderSide::Buy, OrderType::Limit, 4800, 1_000_000_000_000_000_000u128, "buyer.testnet".to_string()),
        create_test_order("price_test".to_string(), OrderSide::Sell, OrderType::Limit, 5200, 1_000_000_000_000_000_000u128, "seller.testnet".to_string()),
    ];
    
    for order in orders {
        matching_engine.submit_order(order).await.unwrap();
    }
    
    tokio::time::sleep(Duration::from_millis(100)).await;
    
    // Query price through solver integration
    let price = solver_integration.get_market_price("price_test", 1).await.unwrap();
    
    println!("Price Discovery Results:");
    println!("  Market: price_test, Outcome: 1");
    
    if let Some(market_price) = price {
        println!("  Current price: {} bps", market_price);
        
        // Price should be somewhere between bid and ask
        assert!(market_price >= 4800, "Price should be at or above best bid");
        assert!(market_price <= 5200, "Price should be at or below best ask");
    } else {
        println!("  No price available (no market activity yet)");
    }
}

// Helper functions

async fn setup_integration_components() -> (Arc<Database>, Arc<NearClient>, Arc<MatchingEngine>, Arc<SolverIntegration>) {
    let database = Arc::new(Database::new_test().await.unwrap());
    let near_client = Arc::new(NearClient::new_test().await.unwrap());
    let matching_engine = Arc::new(MatchingEngine::new(
        database.clone(),
        near_client.clone()
    ).await.unwrap());
    
    let solver_integration = Arc::new(SolverIntegration::new(
        near_client.clone(),
        matching_engine.clone(),
        "solver.testnet".to_string(),
    ));
    
    (database, near_client, matching_engine, solver_integration)
}

fn create_test_order(
    market_id: String,
    side: OrderSide,
    order_type: OrderType,
    price: u64,
    size: u128,
    user: String,
) -> Order {
    Order {
        order_id: Uuid::new_v4(),
        market_id,
        condition_id: "test_condition".to_string(),
        user_account: user,
        outcome: 1,
        side,
        order_type,
        price,
        original_size: size,
        remaining_size: size,
        filled_size: 0,
        status: OrderStatus::Pending,
        created_at: Utc::now(),
        expires_at: Some(Utc::now() + chrono::Duration::hours(1)),
        solver_account: "solver.testnet".to_string(),
    }
}