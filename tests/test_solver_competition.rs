use near_workspaces::{Account, Contract, Worker};
use serde_json::json;

// Solver competition tests following NEAR Intent workshop patterns
// Tests multiple solvers competing for intents and performance comparison

#[tokio::test]
async fn test_multiple_solver_registration() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier = worker.dev_deploy(&wasm).await?;
    let solver_a = worker.dev_deploy(&wasm).await?;
    let solver_b = worker.dev_deploy(&wasm).await?;
    let solver_c = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    println!("🏁 Testing multiple solver registration and competition");
    
    // Initialize verifier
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
    
    // Initialize solvers with different fee structures
    let solver_configs = vec![
        (solver_a.id(), 10), // 0.1% fee - most competitive
        (solver_b.id(), 20), // 0.2% fee - medium
        (solver_c.id(), 50), // 0.5% fee - highest
    ];
    
    for (solver_contract, fee_bps) in &solver_configs {
        let solver = if solver_contract == solver_a.id() {
            &solver_a
        } else if solver_contract == solver_b.id() {
            &solver_b
        } else {
            &solver_c
        };
        
        solver.call("new")
            .args_json(json!({
                "owner_id": owner.id(),
                "verifier_contract": verifier.id(),
                "ctf_contract": "ctf.near",
                "usdc_token": "usdc.near",
                "orderbook_authority": "orderbook.near",
                "solver_fee_bps": fee_bps,
                "min_order_size": "1000000"
            }))
            .transact()
            .await?;
        
        // Register each solver
        let register_result = owner.call(verifier.id(), "register_solver")
            .args_json(json!({"solver": solver_contract}))
            .transact()
            .await?;
        
        assert!(register_result.is_success(), "Solver {} registration failed", solver_contract);
        println!("✅ Solver {} registered with {}bps fee", solver_contract, fee_bps);
    }
    
    // Verify all solvers are registered
    let registered_solvers: Vec<String> = verifier
        .view("get_registered_solvers")
        .await?
        .json()?;
    
    assert_eq!(registered_solvers.len(), 3, "Should have 3 registered solvers");
    println!("✅ All solvers registered successfully: {}", registered_solvers.len());
    
    Ok(())
}

#[tokio::test]
async fn test_solver_competition_performance() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier = worker.dev_deploy(&wasm).await?;
    let fast_solver = worker.dev_deploy(&wasm).await?;
    let slow_solver = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    println!("⚡ Testing solver competition performance");
    
    // Initialize verifier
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
    
    // Initialize fast solver (low fees)
    fast_solver.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier.id(),
            "ctf_contract": "ctf.near",
            "usdc_token": "usdc.near",
            "orderbook_authority": "orderbook.near",
            "solver_fee_bps": 5, // Very competitive 0.05%
            "min_order_size": "500000" // Lower minimum
        }))
        .transact()
        .await?;
    
    // Initialize slow solver (higher fees) 
    slow_solver.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier.id(),
            "ctf_contract": "ctf.near",
            "usdc_token": "usdc.near",
            "orderbook_authority": "orderbook.near",
            "solver_fee_bps": 100, // Higher 1% fee
            "min_order_size": "2000000" // Higher minimum
        }))
        .transact()
        .await?;
    
    // Register both solvers
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": fast_solver.id()}))
        .transact()
        .await?;
        
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": slow_solver.id()}))
        .transact()
        .await?;
    
    // Create market for testing
    let market_id: String = user.call(verifier.id(), "create_market")
        .args_json(json!({
            "title": "Solver Competition Market",
            "description": "Testing solver performance",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "test",
            "resolver": owner.id()
        }))
        .transact()
        .await?
        .json()?;
    
    println!("✅ Market created for solver competition");
    
    // Test intents with both solvers
    let test_intents = vec![
        ("fast-solver-test-1", fast_solver.id(), "5000000"),
        ("slow-solver-test-1", slow_solver.id(), "5000000"),
        ("fast-solver-test-2", fast_solver.id(), "10000000"),
        ("slow-solver-test-2", slow_solver.id(), "10000000"),
    ];
    
    let mut results = Vec::new();
    
    for (intent_id, solver_id, amount) in test_intents {
        let start_time = std::time::Instant::now();
        
        let intent_result = user.call(verifier.id(), "verify_and_solve")
            .args_json(json!({
                "intent": {
                    "intent_id": intent_id,
                    "user": user.id(),
                    "market_id": market_id,
                    "intent_type": "BuyShares",
                    "outcome": 1,
                    "amount": amount,
                    "max_price": 8000,
                    "min_price": null,
                    "deadline": 1800000000000000000u64,
                    "order_type": "Market"
                },
                "solver_account": solver_id
            }))
            .transact()
            .await?;
        
        let execution_time = start_time.elapsed();
        let success = intent_result.is_success();
        let gas_used = intent_result.total_gas_burnt;
        
        results.push((intent_id, solver_id, success, execution_time, gas_used));
        
        if success {
            // Check execution result
            let execution_result: Option<serde_json::Value> = verifier
                .view("get_execution_result")
                .args_json(json!({"intent_id": intent_id}))
                .await?
                .json()?;
            
            if let Some(result) = execution_result {
                println!("✅ {} executed by {} - Success: {} - Time: {:?} - Gas: {} - Fee: {}",
                    intent_id, solver_id, success, execution_time, gas_used,
                    result.get("fee_amount").unwrap_or(&json!("unknown"))
                );
            }
        } else {
            println!("❌ {} failed with {} - Time: {:?} - Gas: {}",
                intent_id, solver_id, execution_time, gas_used
            );
        }
    }
    
    // Analyze results
    let fast_solver_results: Vec<_> = results.iter()
        .filter(|(_, solver_id, _, _, _)| solver_id == fast_solver.id())
        .collect();
    
    let slow_solver_results: Vec<_> = results.iter()
        .filter(|(_, solver_id, _, _, _)| solver_id == slow_solver.id())
        .collect();
    
    let fast_success_rate = fast_solver_results.iter()
        .filter(|(_, _, success, _, _)| *success)
        .count() as f64 / fast_solver_results.len() as f64;
    
    let slow_success_rate = slow_solver_results.iter()
        .filter(|(_, _, success, _, _)| *success)
        .count() as f64 / slow_solver_results.len() as f64;
    
    println!("📊 SOLVER PERFORMANCE ANALYSIS:");
    println!("Fast Solver ({}) - Success Rate: {:.1}%", fast_solver.id(), fast_success_rate * 100.0);
    println!("Slow Solver ({}) - Success Rate: {:.1}%", slow_solver.id(), slow_success_rate * 100.0);
    
    // Fast solver should have better or equal performance
    assert!(fast_success_rate >= slow_success_rate, "Fast solver should perform at least as well");
    
    Ok(())
}

#[tokio::test]
async fn test_solver_failure_handling() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier = worker.dev_deploy(&wasm).await?;
    let good_solver = worker.dev_deploy(&wasm).await?;
    let bad_solver = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    println!("💥 Testing solver failure handling");
    
    // Initialize verifier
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
    
    // Initialize good solver
    good_solver.call("new")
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
    
    // Initialize bad solver with impossible minimum order size
    bad_solver.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier.id(),
            "ctf_contract": "ctf.near",
            "usdc_token": "usdc.near",
            "orderbook_authority": "orderbook.near", 
            "solver_fee_bps": 20,
            "min_order_size": "1000000000000" // Unreasonably high minimum
        }))
        .transact()
        .await?;
    
    // Register both solvers
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": good_solver.id()}))
        .transact()
        .await?;
        
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": bad_solver.id()}))
        .transact()
        .await?;
    
    // Create test market
    let market_id: String = user.call(verifier.id(), "create_market")
        .args_json(json!({
            "title": "Failure Handling Test Market",
            "description": "Testing solver failure scenarios",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "test",
            "resolver": owner.id()
        }))
        .transact()
        .await?
        .json()?;
    
    // Test with good solver (should succeed)
    let good_intent = user.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "good-solver-test",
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
            "solver_account": good_solver.id()
        }))
        .transact()
        .await?;
    
    assert!(good_intent.is_success(), "Good solver should succeed");
    
    // Verify intent is not pending (callback completed)
    let is_pending: bool = verifier
        .view("is_intent_pending")
        .args_json(json!({"intent_id": "good-solver-test"}))
        .await?
        .json()?;
    
    assert!(!is_pending, "Intent should not be pending after completion");
    
    // Test with bad solver (should handle failure gracefully)
    let bad_intent = user.call(verifier.id(), "verify_and_solve")
        .args_json(json!({
            "intent": {
                "intent_id": "bad-solver-test",
                "user": user.id(),
                "market_id": market_id,
                "intent_type": "BuyShares",
                "outcome": 1,
                "amount": "5000000", // Below bad solver's minimum
                "max_price": 7000,
                "min_price": null,
                "deadline": 1800000000000000000u64,
                "order_type": "Limit"
            },
            "solver_account": bad_solver.id()
        }))
        .transact()
        .await?;
    
    // The verifier call itself should succeed (passes verification)
    // But the solver execution might fail due to its constraints
    assert!(bad_intent.is_success(), "Verifier should accept valid intent");
    
    // Check if the intent is still pending or was handled
    let bad_pending: bool = verifier
        .view("is_intent_pending")
        .args_json(json!({"intent_id": "bad-solver-test"}))
        .await?
        .json()?;
    
    println!("✅ Good solver completed successfully");
    println!("✅ Bad solver failure handled gracefully (pending: {})", bad_pending);
    
    // Get all pending intents to see overall system state
    let pending_intents: Vec<String> = verifier
        .view("get_pending_intents")
        .await?
        .json()?;
    
    println!("📊 Total pending intents: {}", pending_intents.len());
    
    Ok(())
}