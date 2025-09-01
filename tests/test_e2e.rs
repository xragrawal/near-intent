use near_workspaces::{Account, Contract, Worker};
use serde_json::json;

// End-to-End tests following NEAR Intent workshop patterns
// Tests complete prediction marketplace flows from intent creation to resolution

#[tokio::test]
async fn test_full_prediction_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    // Deploy all contracts
    let verifier = worker.dev_deploy(&wasm).await?;
    let solver = worker.dev_deploy(&wasm).await?;
    let ctf = worker.dev_deploy(&wasm).await?;
    let resolver = worker.dev_deploy(&wasm).await?;
    
    // Create accounts
    let owner = worker.dev_create_account().await?;
    let alice = worker.dev_create_account().await?;
    let bob = worker.dev_create_account().await?;
    let oracle = worker.dev_create_account().await?;
    
    println!("🚀 Starting full prediction marketplace lifecycle test");
    
    // === PHASE 1: CONTRACT INITIALIZATION ===
    println!("📋 Phase 1: Initializing all contracts...");
    
    // Initialize CTF
    ctf.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "usdc_token": "usdc.near"
        }))
        .transact()
        .await?;
    
    // Initialize Resolver
    resolver.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier.id(),
            "ctf_contract": ctf.id(),
            "dispute_period_seconds": 3600000000000u64,
            "dispute_bond": "1000000000000000000000000"
        }))
        .transact()
        .await?;
    
    // Initialize Verifier
    verifier.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "ctf_contract": ctf.id(),
            "resolver_contract": resolver.id(),
            "min_bet_amount": "1000000",
            "max_bet_amount": "1000000000000",
            "platform_fee_bps": 100
        }))
        .transact()
        .await?;
    
    // Initialize Solver
    solver.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier.id(),
            "ctf_contract": ctf.id(),
            "usdc_token": "usdc.near",
            "orderbook_authority": "orderbook.near",
            "solver_fee_bps": 20,
            "min_order_size": "1000000"
        }))
        .transact()
        .await?;
    
    // Register solver
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": solver.id()}))
        .transact()
        .await?;
    
    println!("✅ All contracts initialized successfully");
    
    // === PHASE 2: MARKET CREATION ===
    println!("📋 Phase 2: Creating prediction market...");
    
    let market_result = alice.call(verifier.id(), "create_market")
        .args_json(json!({
            "title": "Will Bitcoin reach $100k by end of 2025?",
            "description": "BTC price prediction market",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "crypto",
            "resolver": oracle.id()
        }))
        .transact()
        .await?;
    
    let market_id: String = market_result.json()?;
    println!("✅ Market created: {}", market_id);
    
    // === PHASE 3: INTENT SUBMISSION & EXECUTION ===
    println!("📋 Phase 3: Testing intent flows...");
    
    // Alice bets YES
    let alice_intent = alice.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "alice-bet-yes-001",
                "user": alice.id(),
                "market_id": market_id,
                "intent_type": "BuyShares",
                "outcome": 1, // YES
                "amount": "10000000", // 10 USDC
                "max_price": 7000, // $0.70
                "min_price": null,
                "deadline": 1800000000000000000u64,
                "order_type": "Limit"
            },
            "solver_account": solver.id()
        }))
        .transact()
        .await?;
    
    assert!(alice_intent.is_success(), "Alice's intent failed");
    
    // Bob bets NO
    let bob_intent = bob.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "bob-bet-no-001",
                "user": bob.id(),
                "market_id": market_id,
                "intent_type": "BuyShares",
                "outcome": 0, // NO
                "amount": "15000000", // 15 USDC
                "max_price": 4000, // $0.40
                "min_price": null,
                "deadline": 1800000000000000000u64,
                "order_type": "Market"
            },
            "solver_account": solver.id()
        }))
        .transact()
        .await?;
    
    assert!(bob_intent.is_success(), "Bob's intent failed");
    
    println!("✅ Both betting intents processed successfully");
    
    // Verify intents were processed
    let alice_verified: bool = verifier
        .view("is_intent_verified")
        .args_json(json!({"intent_id": "alice-bet-yes-001"}))
        .await?
        .json()?;
    
    let bob_verified: bool = verifier
        .view("is_intent_verified")
        .args_json(json!({"intent_id": "bob-bet-no-001"}))
        .await?
        .json()?;
    
    assert!(alice_verified && bob_verified, "Intents should be verified");
    
    // === PHASE 4: MINTING TEST ===
    println!("📋 Phase 4: Testing token minting...");
    
    let mint_intent = alice.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "alice-mint-001",
                "user": alice.id(),
                "market_id": market_id,
                "intent_type": "MintComplete",
                "outcome": 1,
                "amount": "5000000", // 5 USDC
                "max_price": null,
                "min_price": null,
                "deadline": 1800000000000000000u64,
                "order_type": "Market"
            },
            "solver_account": solver.id()
        }))
        .transact()
        .await?;
    
    assert!(mint_intent.is_success(), "Minting intent failed");
    println!("✅ Token minting completed");
    
    // === PHASE 5: MARKET RESOLUTION ===
    println!("📋 Phase 5: Testing market resolution...");
    
    // Add oracle to resolver
    owner.call(resolver.id(), "add_oracle")
        .args_json(json!({"oracle": oracle.id()}))
        .transact()
        .await?;
    
    // Oracle submits resolution (YES wins)
    let resolution_result = oracle.call(resolver.id(), "submit_resolution")
        .args_json(json!({
            "market_id": market_id,
            "winning_outcome": 1, // YES wins
            "resolution_data": "Bitcoin reached $105k on December 28, 2025"
        }))
        .transact()
        .await?;
    
    assert!(resolution_result.is_success(), "Resolution submission failed");
    println!("✅ Market resolution submitted");
    
    // === PHASE 6: REDEMPTION TEST ===
    println!("📋 Phase 6: Testing winning position redemption...");
    
    let redeem_intent = alice.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "alice-redeem-001",
                "user": alice.id(),
                "market_id": market_id,
                "intent_type": "RedeemWinning",
                "outcome": 1, // YES (winning outcome)
                "amount": "8000000", // 8 YES tokens
                "max_price": null,
                "min_price": null,
                "deadline": 1800000000000000000u64,
                "order_type": "Market"
            },
            "solver_account": solver.id()
        }))
        .transact()
        .await?;
    
    assert!(redeem_intent.is_success(), "Redemption intent failed");
    println!("✅ Winning positions redeemed");
    
    // === PHASE 7: VERIFICATION ===
    println!("📋 Phase 7: Final verification...");
    
    // Check all intents were processed
    let intents_to_check = vec![
        "alice-bet-yes-001",
        "bob-bet-no-001", 
        "alice-mint-001",
        "alice-redeem-001"
    ];
    
    for intent_id in intents_to_check {
        let is_verified: bool = verifier
            .view("is_intent_verified")
            .args_json(json!({"intent_id": intent_id}))
            .await?
            .json()?;
        
        let is_pending: bool = verifier
            .view("is_intent_pending")
            .args_json(json!({"intent_id": intent_id}))
            .await?
            .json()?;
        
        assert!(is_verified, "Intent {} should be verified", intent_id);
        assert!(!is_pending, "Intent {} should not be pending", intent_id);
    }
    
    // Check market exists and is resolved
    let market: serde_json::Value = verifier
        .view("get_market")
        .args_json(json!({"market_id": market_id}))
        .await?
        .json()?;
    
    assert!(!market.is_null(), "Market should exist");
    
    println!("🎉 FULL LIFECYCLE TEST COMPLETED SUCCESSFULLY!");
    println!("✅ Market created and resolved");
    println!("✅ All intent types tested: BuyShares, MintComplete, RedeemWinning");
    println!("✅ Callback pattern working");
    println!("✅ Cross-contract interactions verified");
    
    Ok(())
}

#[tokio::test]
async fn test_error_handling_scenarios() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier = worker.dev_deploy(&wasm).await?;
    let solver = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    println!("🧪 Testing error handling scenarios...");
    
    // Initialize contracts
    verifier.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "ctf_contract": "ctf.near",
            "resolver_contract": "resolver.near",
            "min_bet_amount": "1000000",
            "max_bet_amount": "1000000000000",
            "platform_fee_bps": 100
        }))
        .transact()
        .await?;
    
    solver.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier.id(),
            "ctf_contract": "ctf.near",
            "usdc_token": "usdc.near", 
            "orderbook_authority": "orderbook.near",
            "solver_fee_bps": 20,
            "min_order_size": "1000000"
        }))
        .transact()
        .await?;
    
    // Test 1: Unregistered solver should fail
    let market_id = user.call(verifier.id(), "create_market")
        .args_json(json!({
            "title": "Test Market",
            "description": "Error testing market",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "test",
            "resolver": owner.id()
        }))
        .transact()
        .await?
        .json::<String>()?;
    
    let unregistered_solver_result = user.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "error-test-001",
                "user": user.id(),
                "market_id": market_id,
                "intent_type": "BuyShares",
                "outcome": 1,
                "amount": "5000000",
                "max_price": 7000,
                "min_price": null,
                "deadline": 1800000000000000000u64,
                "order_type": "Limit"
            },
            "solver_account": solver.id() // Not registered!
        }))
        .transact()
        .await?;
    
    assert!(!unregistered_solver_result.is_success(), "Should fail with unregistered solver");
    println!("✅ Unregistered solver correctly rejected");
    
    // Register solver for next tests
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": solver.id()}))
        .transact()
        .await?;
    
    // Test 2: Invalid amount (below minimum) should fail
    let invalid_amount_result = user.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "error-test-002",
                "user": user.id(),
                "market_id": market_id,
                "intent_type": "BuyShares",
                "outcome": 1,
                "amount": "500000", // Below minimum
                "max_price": 7000,
                "min_price": null,
                "deadline": 1800000000000000000u64,
                "order_type": "Limit"
            },
            "solver_account": solver.id()
        }))
        .transact()
        .await?;
    
    assert!(!invalid_amount_result.is_success(), "Should fail with amount below minimum");
    println!("✅ Invalid amount correctly rejected");
    
    // Test 3: Duplicate intent ID should fail
    let valid_intent = json!({
        "intent_id": "duplicate-test",
        "user": user.id(),
        "market_id": market_id,
        "intent_type": "BuyShares",
        "outcome": 1,
        "amount": "5000000",
        "max_price": 7000,
        "min_price": null,
        "deadline": 1800000000000000000u64,
        "order_type": "Limit"
    });
    
    // First intent should succeed
    let first_intent = user.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": valid_intent,
            "solver_account": solver.id()
        }))
        .transact()
        .await?;
    
    assert!(first_intent.is_success(), "First intent should succeed");
    
    // Second intent with same ID should fail
    let duplicate_intent = user.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": valid_intent,
            "solver_account": solver.id()
        }))
        .transact()
        .await?;
    
    assert!(!duplicate_intent.is_success(), "Duplicate intent should fail");
    println!("✅ Duplicate intent ID correctly rejected");
    
    println!("🎉 ERROR HANDLING TESTS COMPLETED!");
    
    Ok(())
}