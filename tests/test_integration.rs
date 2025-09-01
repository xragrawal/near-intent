use near_workspaces::{Account, Contract, Worker};
use serde_json::json;

// Integration tests following NEAR Intent workshop testing patterns
#[tokio::test]
async fn test_verifier_solver_integration() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    // Deploy contracts
    let verifier_contract = worker.dev_deploy(&wasm).await?;
    let solver_contract = worker.dev_deploy(&wasm).await?;
    let ctf_contract = worker.dev_deploy(&wasm).await?;
    let resolver_contract = worker.dev_deploy(&wasm).await?;
    
    // Create test accounts
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    // Initialize verifier contract
    let verifier_init_result = verifier_contract
        .call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "ctf_contract": ctf_contract.id(),
            "resolver_contract": resolver_contract.id(),
            "min_bet_amount": "1000000", // 1 USDC
            "max_bet_amount": "1000000000000", // 1M USDC
            "platform_fee_bps": 100 // 1%
        }))
        .transact()
        .await?;
    
    assert!(verifier_init_result.is_success(), "Verifier initialization failed");
    
    // Initialize solver contract
    let solver_init_result = solver_contract
        .call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier_contract.id(),
            "ctf_contract": ctf_contract.id(),
            "usdc_token": "usdc.near",
            "orderbook_authority": "orderbook.near",
            "solver_fee_bps": 20, // 0.2%
            "min_order_size": "1000000"
        }))
        .transact()
        .await?;
    
    assert!(solver_init_result.is_success(), "Solver initialization failed");
    
    // Initialize CTF contract
    let ctf_init_result = ctf_contract
        .call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "usdc_token": "usdc.near"
        }))
        .transact()
        .await?;
    
    assert!(ctf_init_result.is_success(), "CTF initialization failed");
    
    // Initialize resolver contract
    let resolver_init_result = resolver_contract
        .call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier_contract.id(),
            "ctf_contract": ctf_contract.id(),
            "dispute_period_seconds": 3600000000000u64, // 1 hour
            "dispute_bond": "1000000000000000000000000" // 1 NEAR
        }))
        .transact()
        .await?;
    
    assert!(resolver_init_result.is_success(), "Resolver initialization failed");
    
    // Register solver with verifier
    let register_result = owner
        .call(verifier_contract.id(), "register_solver")
        .args_json(json!({
            "solver": solver_contract.id()
        }))
        .transact()
        .await?;
    
    assert!(register_result.is_success(), "Solver registration failed");
    
    // Create a market
    let market_result = user
        .call(verifier_contract.id(), "create_market")
        .args_json(json!({
            "title": "Will BTC reach $100k by 2025?",
            "description": "Bitcoin price prediction market",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "crypto",
            "resolver": owner.id()
        }))
        .transact()
        .await?;
    
    assert!(market_result.is_success(), "Market creation failed");
    let market_id: String = market_result.json()?;
    
    println!("✅ Integration test: All contracts initialized successfully");
    println!("✅ Market created: {}", market_id);
    
    Ok(())
}

#[tokio::test] 
async fn test_complete_intent_flow() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    // Deploy and initialize contracts (shortened version)
    let verifier_contract = worker.dev_deploy(&wasm).await?;
    let solver_contract = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    // Initialize contracts (minimal setup)
    verifier_contract
        .call("new")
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
    
    solver_contract
        .call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier_contract.id(),
            "ctf_contract": "ctf.near",
            "usdc_token": "usdc.near",
            "orderbook_authority": "orderbook.near",
            "solver_fee_bps": 20,
            "min_order_size": "1000000"
        }))
        .transact()
        .await?;
    
    // Register solver
    owner
        .call(verifier_contract.id(), "register_solver")
        .args_json(json!({"solver": solver_contract.id()}))
        .transact()
        .await?;
    
    // Create market
    let market_result = user
        .call(verifier_contract.id(), "create_market")
        .args_json(json!({
            "title": "Test Market",
            "description": "Test prediction market",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "test",
            "resolver": owner.id()
        }))
        .transact()
        .await?;
    
    let market_id: String = market_result.json()?;
    
    // Test intent verification and solving
    let intent_result = user
        .call(verifier_contract.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "test-intent-001",
                "user": user.id(),
                "market_id": market_id,
                "intent_type": "BuyShares",
                "outcome": 1,
                "amount": "10000000",
                "max_price": 7500,
                "min_price": null,
                "deadline": 1500000000000000000u64,
                "order_type": "Limit"
            },
            "solver_account": solver_contract.id()
        }))
        .transact()
        .await?;
    
    assert!(intent_result.is_success(), "Intent verification and solving failed");
    
    // Check intent was processed
    let is_verified: bool = verifier_contract
        .view("is_intent_verified")
        .args_json(json!({"intent_id": "test-intent-001"}))
        .await?
        .json()?;
    
    assert!(is_verified, "Intent should be verified");
    
    println!("✅ Complete intent flow test passed");
    println!("✅ Intent verified: {}", is_verified);
    
    Ok(())
}

#[tokio::test]
async fn test_solver_execution_callback() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier_contract = worker.dev_deploy(&wasm).await?;
    let solver_contract = worker.dev_deploy(&wasm).await?;
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    // Initialize contracts
    verifier_contract
        .call("new")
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
        
    solver_contract
        .call("new") 
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier_contract.id(),
            "ctf_contract": "ctf.near",
            "usdc_token": "usdc.near",
            "orderbook_authority": "orderbook.near",
            "solver_fee_bps": 20,
            "min_order_size": "1000000"
        }))
        .transact()
        .await?;
    
    // Register solver and create market
    owner
        .call(verifier_contract.id(), "register_solver")
        .args_json(json!({"solver": solver_contract.id()}))
        .transact()
        .await?;
        
    let market_id: String = user
        .call(verifier_contract.id(), "create_market")
        .args_json(json!({
            "title": "Callback Test Market",
            "description": "Testing solver callback",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64, 
            "category": "test",
            "resolver": owner.id()
        }))
        .transact()
        .await?
        .json()?;
    
    // Execute intent with callback
    let callback_result = user
        .call(verifier_contract.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "callback-test-001",
                "user": user.id(),
                "market_id": market_id,
                "intent_type": "BuyShares",
                "outcome": 1,
                "amount": "5000000",
                "max_price": 8000,
                "min_price": null,
                "deadline": 1500000000000000000u64,
                "order_type": "Market"
            },
            "solver_account": solver_contract.id()
        }))
        .transact()
        .await?;
    
    assert!(callback_result.is_success(), "Callback intent failed");
    
    // Verify callback was executed - check if intent is no longer pending
    let is_pending: bool = verifier_contract
        .view("is_intent_pending")
        .args_json(json!({"intent_id": "callback-test-001"}))
        .await?
        .json()?;
    
    // If callback worked, intent should not be pending anymore
    assert!(!is_pending, "Intent should not be pending after callback");
    
    println!("✅ Solver callback test passed");
    println!("✅ Intent processing completed with callback");
    
    Ok(())
}