use near_workspaces::{Account, Contract, Worker};
use serde_json::json;
use std::time::Instant;

// Performance and gas consumption tests following NEAR Intent workshop patterns
// Tests gas efficiency and performance metrics critical for intent systems

#[tokio::test]
async fn test_gas_consumption_benchmarks() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier = worker.dev_deploy(&wasm).await?;
    let solver = worker.dev_deploy(&wasm).await?;
    let ctf = worker.dev_deploy(&wasm).await?;
    let resolver = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    println!("⛽ Testing gas consumption benchmarks for intent operations");
    
    // === INITIALIZATION GAS COSTS ===
    println!("📊 Phase 1: Contract initialization gas costs");
    
    let ctf_init = ctf.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "usdc_token": "usdc.near"
        }))
        .transact()
        .await?;
    
    let resolver_init = resolver.call("new")
        .args_json(json!({
            "owner_id": owner.id(),
            "verifier_contract": verifier.id(),
            "ctf_contract": ctf.id(),
            "dispute_period_seconds": 3600000000000u64,
            "dispute_bond": "1000000000000000000000000"
        }))
        .transact()
        .await?;
    
    let verifier_init = verifier.call("new")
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
    
    let solver_init = solver.call("new")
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
    
    println!("⛽ CTF initialization: {} gas", ctf_init.total_gas_burnt);
    println!("⛽ Resolver initialization: {} gas", resolver_init.total_gas_burnt);
    println!("⛽ Verifier initialization: {} gas", verifier_init.total_gas_burnt);
    println!("⛽ Solver initialization: {} gas", solver_init.total_gas_burnt);
    
    // Register solver
    let register_result = owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": solver.id()}))
        .transact()
        .await?;
    
    println!("⛽ Solver registration: {} gas", register_result.total_gas_burnt);
    
    // === MARKET OPERATIONS GAS COSTS ===
    println!("📊 Phase 2: Market operation gas costs");
    
    let market_creation = user.call(verifier.id(), "create_market")
        .args_json(json!({
            "title": "Gas Test Market - Will ETH reach $10k?",
            "description": "Ethereum price prediction for gas testing",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "crypto",
            "resolver": owner.id()
        }))
        .transact()
        .await?;
    
    let market_id: String = market_creation.json()?;
    println!("⛽ Market creation: {} gas", market_creation.total_gas_burnt);
    
    // === INTENT OPERATIONS GAS COSTS ===
    println!("📊 Phase 3: Intent operation gas costs");
    
    let intent_types = vec![
        ("BuyShares", "buy-shares-gas-test"),
        ("SellShares", "sell-shares-gas-test"), 
        ("MintComplete", "mint-complete-gas-test"),
        ("RedeemWinning", "redeem-winning-gas-test"),
    ];
    
    let mut gas_results = Vec::new();
    
    for (intent_type, intent_id) in intent_types {
        let intent_execution = user.call(verifier.id(), "verify_and_solve")
            .args_json(json!({
                "intent": {
                    "intent_id": intent_id,
                    "user": user.id(),
                    "market_id": market_id,
                    "intent_type": intent_type,
                    "outcome": 1,
                    "amount": "5000000",
                    "max_price": if intent_type == "MintComplete" || intent_type == "RedeemWinning" { null } else { 7500 },
                    "min_price": null,
                    "deadline": 1800000000000000000u64,
                    "order_type": "Market"
                },
                "solver_account": solver.id()
            }))
            .transact()
            .await?;
        
        let gas_used = intent_execution.total_gas_burnt;
        gas_results.push((intent_type, gas_used));
        
        println!("⛽ {} intent: {} gas", intent_type, gas_used);
        
        // Verify intent completed successfully
        if intent_execution.is_success() {
            let is_pending: bool = verifier
                .view("is_intent_pending")
                .args_json(json!({"intent_id": intent_id}))
                .await?
                .json()?;
            
            println!("   ✅ Intent {} completed (pending: {})", intent_id, is_pending);
        } else {
            println!("   ❌ Intent {} failed", intent_id);
        }
    }
    
    // === VIEW OPERATIONS GAS COSTS ===
    println!("📊 Phase 4: View operation costs (should be minimal)");
    
    let view_operations = vec![
        ("is_intent_verified", json!({"intent_id": "buy-shares-gas-test"})),
        ("is_intent_pending", json!({"intent_id": "buy-shares-gas-test"})),
        ("get_market", json!({"market_id": market_id})),
        ("get_execution_result", json!({"intent_id": "buy-shares-gas-test"})),
        ("get_pending_intents", json!({})),
    ];
    
    for (operation, args) in view_operations {
        let start_time = Instant::now();
        let _result: serde_json::Value = verifier
            .view(operation)
            .args_json(args)
            .await?
            .json()?;
        let elapsed = start_time.elapsed();
        
        println!("🔍 {} view: {:?}", operation, elapsed);
    }
    
    // === GAS ANALYSIS ===
    println!("📊 GAS CONSUMPTION ANALYSIS:");
    
    let total_intent_gas: u64 = gas_results.iter().map(|(_, gas)| gas).sum();
    let avg_intent_gas = total_intent_gas / gas_results.len() as u64;
    
    println!("   Total intent gas: {} TGas", total_intent_gas as f64 / 1e12);
    println!("   Average intent gas: {} TGas", avg_intent_gas as f64 / 1e12);
    
    // Find most/least expensive operations
    let max_gas = gas_results.iter().max_by_key(|(_, gas)| gas).unwrap();
    let min_gas = gas_results.iter().min_by_key(|(_, gas)| gas).unwrap();
    
    println!("   Most expensive: {} ({} TGas)", max_gas.0, max_gas.1 as f64 / 1e12);
    println!("   Least expensive: {} ({} TGas)", min_gas.0, min_gas.1 as f64 / 1e12);
    
    // Gas efficiency checks
    const MAX_ACCEPTABLE_INTENT_GAS: u64 = 50_000_000_000_000; // 50 TGas
    
    for (intent_type, gas_used) in &gas_results {
        assert!(
            *gas_used < MAX_ACCEPTABLE_INTENT_GAS,
            "Intent type {} used {} TGas, exceeding limit of {} TGas",
            intent_type,
            *gas_used as f64 / 1e12,
            MAX_ACCEPTABLE_INTENT_GAS as f64 / 1e12
        );
    }
    
    println!("✅ All operations within acceptable gas limits");
    
    Ok(())
}

#[tokio::test]
async fn test_performance_under_load() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier = worker.dev_deploy(&wasm).await?;
    let solver = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let users = futures::future::try_join_all((0..5).map(|_| worker.dev_create_account())).await?;
    
    println!("🚀 Testing performance under load (multiple concurrent intents)");
    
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
    
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": solver.id()}))
        .transact()
        .await?;
    
    // Create market
    let market_id: String = users[0].call(verifier.id(), "create_market")
        .args_json(json!({
            "title": "Load Test Market",
            "description": "Testing system performance under load",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "performance",
            "resolver": owner.id()
        }))
        .transact()
        .await?
        .json()?;
    
    // Execute multiple concurrent intents
    println!("⏱️  Executing {} concurrent intents...", users.len() * 3);
    
    let start_time = Instant::now();
    let mut intent_futures = Vec::new();
    
    for (i, user) in users.iter().enumerate() {
        // Each user creates 3 different intents
        for j in 0..3 {
            let intent_id = format!("load-test-user{}-intent{}", i, j);
            let amount = (5000000 + i * 1000000 + j * 500000).to_string();
            
            let future = user.call(verifier.id(), "verify_and_solve")
                .args_json(json!({
                    "intent": {
                        "intent_id": intent_id,
                        "user": user.id(),
                        "market_id": market_id,
                        "intent_type": if j == 0 { "BuyShares" } else if j == 1 { "SellShares" } else { "MintComplete" },
                        "outcome": if j % 2 == 0 { 1 } else { 0 },
                        "amount": amount,
                        "max_price": if j == 2 { null } else { 6000 + (i * 200) as u64 },
                        "min_price": null,
                        "deadline": 1800000000000000000u64,
                        "order_type": if j % 2 == 0 { "Limit" } else { "Market" }
                    },
                    "solver_account": solver.id()
                }))
                .transact();
            
            intent_futures.push((intent_id, future));
        }
    }
    
    // Wait for all intents to complete
    let mut successful_intents = 0;
    let mut total_gas = 0u64;
    
    for (intent_id, future) in intent_futures {
        match future.await {
            Ok(result) => {
                if result.is_success() {
                    successful_intents += 1;
                    total_gas += result.total_gas_burnt;
                    println!("✅ {} completed", intent_id);
                } else {
                    println!("❌ {} failed", intent_id);
                }
            }
            Err(e) => {
                println!("💥 {} error: {}", intent_id, e);
            }
        }
    }
    
    let total_time = start_time.elapsed();
    let total_intents = users.len() * 3;
    
    // Performance metrics
    println!("📊 LOAD TEST RESULTS:");
    println!("   Total intents: {}", total_intents);
    println!("   Successful intents: {}", successful_intents);
    println!("   Success rate: {:.1}%", (successful_intents as f64 / total_intents as f64) * 100.0);
    println!("   Total time: {:?}", total_time);
    println!("   Average time per intent: {:?}", total_time / total_intents as u32);
    println!("   Total gas used: {} TGas", total_gas as f64 / 1e12);
    println!("   Average gas per intent: {} TGas", (total_gas as f64 / successful_intents as f64) / 1e12);
    
    // Performance assertions
    assert!(successful_intents > 0, "At least some intents should succeed");
    assert!(
        (successful_intents as f64 / total_intents as f64) > 0.8,
        "Success rate should be > 80%"
    );
    assert!(
        total_time.as_secs() < 30,
        "All intents should complete within 30 seconds"
    );
    
    // Check final system state
    let pending_intents: Vec<String> = verifier
        .view("get_pending_intents")
        .await?
        .json()?;
    
    println!("   Final pending intents: {}", pending_intents.len());
    
    // Most intents should be processed (not pending)
    assert!(
        pending_intents.len() < total_intents / 2,
        "Most intents should be processed, not pending"
    );
    
    println!("✅ Performance test completed successfully");
    
    Ok(())
}

#[tokio::test]
async fn test_memory_efficiency() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let verifier = worker.dev_deploy(&wasm).await?;
    let solver = worker.dev_deploy(&wasm).await?;
    
    let owner = worker.dev_create_account().await?;
    let user = worker.dev_create_account().await?;
    
    println!("🧠 Testing memory efficiency and storage costs");
    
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
    
    owner.call(verifier.id(), "register_solver")
        .args_json(json!({"solver": solver.id()}))
        .transact()
        .await?;
    
    // Create multiple markets to test storage efficiency
    let num_markets = 10;
    let mut market_ids = Vec::new();
    
    for i in 0..num_markets {
        let market_result = user.call(verifier.id(), "create_market")
            .args_json(json!({
                "title": format!("Memory Test Market {}", i),
                "description": format!("Testing memory efficiency with market {}", i),
                "end_time": 2000000000000000000u64,
                "resolution_time": 3000000000000000000u64,
                "category": "memory-test",
                "resolver": owner.id()
            }))
            .transact()
            .await?;
        
        let market_id: String = market_result.json()?;
        market_ids.push(market_id);
    }
    
    println!("✅ Created {} markets for memory testing", num_markets);
    
    // Create multiple intents across different markets
    let num_intents_per_market = 5;
    let mut total_intents = 0;
    
    for (market_idx, market_id) in market_ids.iter().enumerate() {
        for intent_idx in 0..num_intents_per_market {
            let intent_id = format!("memory-test-m{}-i{}", market_idx, intent_idx);
            
            let intent_result = user.call(verifier.id(), "verify_and_solve")
                .args_json(json!({
                    "intent": {
                        "intent_id": intent_id,
                        "user": user.id(),
                        "market_id": market_id,
                        "intent_type": match intent_idx % 3 {
                            0 => "BuyShares",
                            1 => "SellShares", 
                            _ => "MintComplete"
                        },
                        "outcome": intent_idx % 2,
                        "amount": ((intent_idx + 1) * 2000000).to_string(),
                        "max_price": if intent_idx % 3 == 2 { null } else { 5000 + (intent_idx * 500) as u64 },
                        "min_price": null,
                        "deadline": 1800000000000000000u64,
                        "order_type": "Market"
                    },
                    "solver_account": solver.id()
                }))
                .transact()
                .await?;
            
            if intent_result.is_success() {
                total_intents += 1;
            }
        }
    }
    
    println!("✅ Created {} total intents across {} markets", total_intents, num_markets);
    
    // Test storage queries to ensure system handles many records efficiently
    let start_time = Instant::now();
    
    // Query all markets
    let mut successful_market_queries = 0;
    for market_id in &market_ids {
        let market: Option<serde_json::Value> = verifier
            .view("get_market")
            .args_json(json!({"market_id": market_id}))
            .await?
            .json()?;
        
        if market.is_some() {
            successful_market_queries += 1;
        }
    }
    
    // Query pending intents
    let pending_intents: Vec<String> = verifier
        .view("get_pending_intents")
        .await?
        .json()?;
    
    // Query registered solvers
    let registered_solvers: Vec<String> = verifier
        .view("get_registered_solvers")
        .await?
        .json()?;
    
    let query_time = start_time.elapsed();
    
    println!("📊 MEMORY EFFICIENCY RESULTS:");
    println!("   Markets created: {}", num_markets);
    println!("   Intents processed: {}", total_intents);
    println!("   Successful market queries: {}", successful_market_queries);
    println!("   Pending intents: {}", pending_intents.len());
    println!("   Registered solvers: {}", registered_solvers.len());
    println!("   Query time for all data: {:?}", query_time);
    
    // Efficiency assertions
    assert_eq!(successful_market_queries, num_markets, "All markets should be queryable");
    assert!(query_time.as_secs() < 5, "Queries should complete quickly");
    assert!(pending_intents.len() <= total_intents, "Pending intents should be reasonable");
    
    // Test that the system can handle the data load without issues
    let final_market_check = user.call(verifier.id(), "create_market")
        .args_json(json!({
            "title": "Final Memory Test Market",
            "description": "Ensuring system still works after many operations",
            "end_time": 2000000000000000000u64,
            "resolution_time": 3000000000000000000u64,
            "category": "final-test",
            "resolver": owner.id()
        }))
        .transact()
        .await?;
    
    assert!(final_market_check.is_success(), "System should still create markets after load");
    
    println!("✅ Memory efficiency test completed - system handles load well");
    
    Ok(())
}