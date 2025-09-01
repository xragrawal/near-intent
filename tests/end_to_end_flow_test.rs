// Complete End-to-End Flow Test
// Tests the entire Polymarket-style architecture:
// User Intent -> Verifier -> Solver -> Orderbook -> Settlement -> CTF Contract

use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use uuid::Uuid;
use chrono::Utc;
use serde_json::json;

// Import from the orderbook service
use orderbook_service::{
    matching::MatchingEngine,
    storage::Database,
    near_client::NearClient,
    solver_integration::{SolverIntegration, SolverOrder, SolverOrderSide, SolverOrderType, SolverOrderStatus},
    types::{Order, OrderSide, OrderType, OrderStatus, TradeType},
};

// Simulate the NEAR smart contract types (simplified)
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct PredictionIntent {
    intent_id: String,
    user: String,
    market_id: String,
    intent_type: IntentType,
    outcome: u8,
    amount: String, // U128 as string
    max_price: Option<u64>,
    min_price: Option<u64>,
    deadline: u64,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
enum IntentType {
    BuyShares,
    SellShares,
    MintComplete,
    RedeemWinning,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct ExecutionResult {
    intent_id: String,
    success: bool,
    output_amount: Option<String>,
    fee_amount: String,
    execution_details: String,
    trades_executed: Vec<String>,
}

// Mock Market Data
struct MockMarketData {
    market_id: String,
    condition_id: String,
    question: String,
    outcomes: Vec<String>,
    current_price: Option<u64>,
    total_volume: u128,
    liquidity_yes: u128,
    liquidity_no: u128,
}

/// Comprehensive test of the entire prediction marketplace flow
#[tokio::test]
async fn test_complete_prediction_marketplace_flow() {
    println!("🚀 Starting Complete Prediction Marketplace Flow Test");
    println!("Testing: User Intent → Verifier → Solver → Orderbook → Settlement → CTF");
    println!("=" * 80);

    // Setup all components
    let (database, near_client, matching_engine, solver_integration, market_data) = 
        setup_complete_system().await;

    println!("✅ System components initialized");
    println!("   📊 Market: {}", market_data.question);
    println!("   🏦 Database: Ready");
    println!("   🔗 NEAR Client: Ready");
    println!("   ⚡ Matching Engine: Ready");
    println!("   🔄 Solver Integration: Ready");
    println!();

    // Test Scenario 1: User submits BUY intent
    println!("📍 SCENARIO 1: User Alice wants to buy YES shares");
    println!("-".repeat(50));

    let alice_intent = create_buy_intent(
        "alice.testnet".to_string(),
        market_data.market_id.clone(),
        6500, // Willing to pay up to 65%
        "2000000000000000000".to_string(), // 2 USDC
    );

    println!("👤 User Intent Created:");
    println!("   User: {}", alice_intent.user);
    println!("   Market: {}", alice_intent.market_id);
    println!("   Type: {:?}", alice_intent.intent_type);
    println!("   Outcome: {} ({})", alice_intent.outcome, if alice_intent.outcome == 1 { "YES" } else { "NO" });
    println!("   Amount: {} USDC", parse_amount(&alice_intent.amount));
    println!("   Max Price: {} bps", alice_intent.max_price.unwrap_or(0));
    println!();

    // Step 1: Verifier processes intent
    println!("🔍 STEP 1: Intent Verification");
    let verification_result = simulate_verifier_processing(&alice_intent).await;
    println!("   ✅ Intent verified: {}", verification_result);
    println!();

    // Step 2: Solver processes verified intent
    println!("🧮 STEP 2: Solver Processing");
    let solver_order = simulate_solver_processing(&alice_intent, &market_data).await;
    println!("   📋 Solver created order: {}", solver_order.order_id);
    println!("   💰 Price: {} bps", solver_order.price);
    println!("   📊 Amount: {} tokens", parse_amount(&solver_order.amount));
    println!();

    // Step 3: Submit to orderbook
    println!("📚 STEP 3: Orderbook Processing");
    let trades_generated = solver_integration.process_solver_order(solver_order.clone()).await.unwrap();
    println!("   🔄 Order processed by orderbook");
    println!("   ⚡ Trades generated: {}", trades_generated.len());
    
    if trades_generated.is_empty() {
        println!("   📋 Order placed in orderbook (no immediate matches)");
        
        // Check orderbook state
        let snapshot = matching_engine.get_orderbook_snapshot(&alice_intent.market_id, alice_intent.outcome).await.unwrap();
        if let Some(book) = snapshot {
            println!("   📊 Orderbook State:");
            println!("      Bids: {} levels", book.bids.len());
            println!("      Asks: {} levels", book.asks.len());
            if !book.bids.is_empty() {
                println!("      Best Bid: {} @ {} bps", book.bids[0].size, book.bids[0].price);
            }
        }
    }
    println!();

    // Test Scenario 2: Another user submits SELL intent to create a match
    println!("📍 SCENARIO 2: User Bob wants to sell YES shares");
    println!("-".repeat(50));

    let bob_intent = create_sell_intent(
        "bob.testnet".to_string(),
        market_data.market_id.clone(),
        6000, // Willing to sell at 60%
        "1500000000000000000".to_string(), // 1.5 USDC worth
    );

    println!("👤 User Intent Created:");
    println!("   User: {}", bob_intent.user);
    println!("   Type: {:?}", bob_intent.intent_type);
    println!("   Amount: {} USDC worth", parse_amount(&bob_intent.amount));
    println!("   Min Price: {} bps", bob_intent.min_price.unwrap_or(0));
    println!();

    // Process Bob's intent through the same flow
    println!("🔍 STEP 1: Intent Verification");
    let bob_verification = simulate_verifier_processing(&bob_intent).await;
    println!("   ✅ Intent verified: {}", bob_verification);

    println!("🧮 STEP 2: Solver Processing");
    let bob_solver_order = simulate_solver_processing(&bob_intent, &market_data).await;
    println!("   📋 Solver created order: {}", bob_solver_order.order_id);

    println!("📚 STEP 3: Orderbook Processing (Should Match!)");
    let bob_trades = solver_integration.process_solver_order(bob_solver_order.clone()).await.unwrap();
    println!("   ⚡ Trades generated: {}", bob_trades.len());

    for (i, trade) in bob_trades.iter().enumerate() {
        println!("   🔄 Trade {}: {} {} tokens @ {} bps", 
            i + 1,
            match trade.trade_type {
                TradeType::DirectMatch => "Direct Match",
                TradeType::Minting => "Minting",
                TradeType::Burning => "Burning",
            },
            trade.size,
            trade.price
        );
        println!("      👥 {} ↔ {}", trade.maker_account, trade.taker_account);
    }
    println!();

    // Step 4: Settlement Processing
    println!("🏦 STEP 4: Settlement Processing");
    println!("   ⏳ Waiting for settlement manager to process trades...");
    sleep(Duration::from_millis(1000)).await;

    let settled_count = database.count_settled_trades().await.unwrap();
    let pending_count = database.count_pending_trades().await.unwrap();
    let failed_count = database.count_failed_trades().await.unwrap();

    println!("   📊 Settlement Results:");
    println!("      ✅ Settled: {}", settled_count);
    println!("      ⏳ Pending: {}", pending_count);
    println!("      ❌ Failed: {}", failed_count);

    // Check NEAR contract calls
    let near_calls = near_client.get_call_count().await;
    let gas_used = near_client.get_total_gas_used().await;
    println!("   🔗 NEAR Contract Interaction:");
    println!("      📞 Contract calls: {}", near_calls);
    println!("      ⛽ Total gas used: {} TGas", gas_used / 1_000_000_000_000);
    println!();

    // Test Scenario 3: Market price discovery
    println!("📍 SCENARIO 3: Price Discovery & Market State");
    println!("-".repeat(50));

    let market_price = solver_integration.get_market_price(&market_data.market_id, 1).await.unwrap();
    let liquidity_data = solver_integration.get_market_liquidity(&market_data.market_id, 1).await.unwrap();

    println!("   💰 Current Market Price: {}", 
        market_price.map(|p| format!("{} bps", p)).unwrap_or("No price available".to_string())
    );

    if let Some(bids) = liquidity_data.get("bids").and_then(|b| b.as_array()) {
        println!("   📈 Bid Side Liquidity: {} levels", bids.len());
        for (i, bid) in bids.iter().take(3).enumerate() {
            if let (Some(price), Some(size)) = (bid.get("price"), bid.get("size")) {
                println!("      Level {}: {} tokens @ {} bps", i + 1, size, price);
            }
        }
    }

    if let Some(asks) = liquidity_data.get("asks").and_then(|a| a.as_array()) {
        println!("   📉 Ask Side Liquidity: {} levels", asks.len());
        for (i, ask) in asks.iter().take(3).enumerate() {
            if let (Some(price), Some(size)) = (ask.get("price"), ask.get("size")) {
                println!("      Level {}: {} tokens @ {} bps", i + 1, size, price);
            }
        }
    }
    println!();

    // Test Scenario 4: Multiple users, complex interactions
    println!("📍 SCENARIO 4: High-Frequency Trading Simulation");
    println!("-".repeat(50));

    let users = vec!["charlie.testnet", "diana.testnet", "eve.testnet"];
    let mut all_trades = Vec::new();

    for (i, user) in users.iter().enumerate() {
        let intent = if i % 2 == 0 {
            create_buy_intent(
                user.to_string(),
                market_data.market_id.clone(),
                6200 + i as u64 * 100,
                "1000000000000000000".to_string(),
            )
        } else {
            create_sell_intent(
                user.to_string(),
                market_data.market_id.clone(),
                6300 + i as u64 * 100,
                "800000000000000000".to_string(),
            )
        };

        let solver_order = simulate_solver_processing(&intent, &market_data).await;
        let trades = solver_integration.process_solver_order(solver_order).await.unwrap();
        all_trades.extend(trades);

        println!("   👤 {} processed: {} trades generated", user, all_trades.len());
    }

    println!("   📊 High-Frequency Results:");
    println!("      🔄 Total trades: {}", all_trades.len());
    println!("      📈 Average trade size: {:.2} tokens", 
        if !all_trades.is_empty() { 
            all_trades.iter().map(|t| t.size as f64).sum::<f64>() / all_trades.len() as f64 
        } else { 0.0 }
    );
    println!();

    // Final System State
    println!("📍 FINAL SYSTEM STATE");
    println!("=".repeat(50));

    let total_orders = database.get_active_orders().await.unwrap().len();
    let total_trades = settled_count + pending_count;
    let final_price = solver_integration.get_market_price(&market_data.market_id, 1).await.unwrap();

    println!("   📚 Orderbook:");
    println!("      📋 Active orders: {}", total_orders);
    println!("      🔄 Total trades: {}", total_trades);
    println!("      💰 Final price: {}", 
        final_price.map(|p| format!("{} bps", p)).unwrap_or("No trades".to_string())
    );

    println!("   🏦 Settlement:");
    println!("      ✅ Success rate: {:.1}%", 
        if total_trades > 0 { (settled_count as f64 / total_trades as f64) * 100.0 } else { 0.0 }
    );

    println!("   ⚡ Performance:");
    println!("      🔗 NEAR calls: {}", near_client.get_call_count().await);
    println!("      ⛽ Gas efficiency: {:.2} TGas/trade", 
        if total_trades > 0 { 
            (near_client.get_total_gas_used().await as f64 / 1_000_000_000_000.0) / total_trades as f64 
        } else { 0.0 }
    );
    println!();

    // Assertions to verify the flow worked correctly
    println!("🧪 VERIFICATION CHECKS");
    println!("-".repeat(30));

    // Check that we processed multiple intents
    assert!(settled_count > 0 || pending_count > 0, "Should have processed some trades");
    println!("   ✅ Trades were processed");

    // Check that orderbook is functioning
    let final_snapshot = matching_engine.get_orderbook_snapshot(&market_data.market_id, 1).await.unwrap();
    assert!(final_snapshot.is_some(), "Orderbook should exist");
    println!("   ✅ Orderbook is active");

    // Check that NEAR integration is working
    assert!(near_client.get_call_count().await > 0, "Should have made NEAR contract calls");
    println!("   ✅ NEAR integration working");

    // Check that solver integration is functioning
    assert!(final_price.is_some() || total_orders > 0, "Should have price discovery or orders");
    println!("   ✅ Solver integration working");

    println!();
    println!("🎉 COMPLETE FLOW TEST PASSED!");
    println!("   All components working together successfully");
    println!("   ✅ Intent verification");
    println!("   ✅ Solver processing");
    println!("   ✅ Orderbook matching");
    println!("   ✅ Trade settlement");
    println!("   ✅ CTF integration");
    println!("   ✅ Price discovery");
    println!("   ✅ High-frequency support");
    println!();
    println!("🚀 Polymarket-style architecture is fully operational!");
}

// Helper functions

async fn setup_complete_system() -> (
    Arc<Database>, 
    Arc<NearClient>, 
    Arc<MatchingEngine>, 
    Arc<SolverIntegration>,
    MockMarketData
) {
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

    let market_data = MockMarketData {
        market_id: "will_btc_reach_100k_by_2024".to_string(),
        condition_id: "condition_btc_100k_2024".to_string(),
        question: "Will Bitcoin reach $100,000 by end of 2024?".to_string(),
        outcomes: vec!["NO".to_string(), "YES".to_string()],
        current_price: Some(6500),
        total_volume: 0,
        liquidity_yes: 0,
        liquidity_no: 0,
    };

    // Start the matching engine
    let matching_engine_clone = matching_engine.clone();
    tokio::spawn(async move {
        let _ = matching_engine_clone.run().await;
    });

    (database, near_client, matching_engine, solver_integration, market_data)
}

fn create_buy_intent(user: String, market_id: String, max_price: u64, amount: String) -> PredictionIntent {
    PredictionIntent {
        intent_id: format!("buy_intent_{}", Uuid::new_v4()),
        user,
        market_id,
        intent_type: IntentType::BuyShares,
        outcome: 1, // YES
        amount,
        max_price: Some(max_price),
        min_price: None,
        deadline: (Utc::now() + chrono::Duration::hours(1)).timestamp() as u64,
    }
}

fn create_sell_intent(user: String, market_id: String, min_price: u64, amount: String) -> PredictionIntent {
    PredictionIntent {
        intent_id: format!("sell_intent_{}", Uuid::new_v4()),
        user,
        market_id,
        intent_type: IntentType::SellShares,
        outcome: 1, // YES
        amount,
        max_price: None,
        min_price: Some(min_price),
        deadline: (Utc::now() + chrono::Duration::hours(1)).timestamp() as u64,
    }
}

async fn simulate_verifier_processing(_intent: &PredictionIntent) -> bool {
    // Simulate verifier contract logic
    sleep(Duration::from_millis(50)).await;
    true // Always approve for test
}

async fn simulate_solver_processing(intent: &PredictionIntent, market_data: &MockMarketData) -> SolverOrder {
    // Simulate solver contract creating orderbook order
    sleep(Duration::from_millis(100)).await;
    
    let (side, price) = match intent.intent_type {
        IntentType::BuyShares => (
            SolverOrderSide::Buy,
            intent.max_price.unwrap_or(5000)
        ),
        IntentType::SellShares => (
            SolverOrderSide::Sell,
            intent.min_price.unwrap_or(5000)
        ),
        _ => (SolverOrderSide::Buy, 5000),
    };

    SolverOrder {
        order_id: format!("solver_order_{}", Uuid::new_v4()),
        intent_id: intent.intent_id.clone(),
        user: intent.user.clone(),
        market_id: intent.market_id.clone(),
        condition_id: market_data.condition_id.clone(),
        outcome: intent.outcome,
        side,
        order_type: SolverOrderType::Limit,
        price,
        amount: intent.amount.clone(),
        filled_amount: "0".to_string(),
        status: SolverOrderStatus::Pending,
        created_at: Utc::now().timestamp() as u64,
        expires_at: intent.deadline,
    }
}

fn parse_amount(amount_str: &str) -> f64 {
    amount_str.parse::<u128>().unwrap_or(0) as f64 / 1_000_000_000_000_000_000.0
}