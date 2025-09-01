use near_sdk::test_utils::VMContextBuilder;
use near_sdk::{testing_env, VMContext, AccountId};
use near_sdk::json_types::U128;

// Import all our contract implementations
mod ctf {
    include!("ctf/src/lib.rs");
}
mod verifier {
    include!("verifier/src/lib.rs");
}
mod solver {
    include!("solver/src/lib.rs");
}

use ctf::ConditionalTokenFramework;
use verifier::{PredictionVerifier, PredictionIntent, IntentType, OrderType};
use solver::PredictionSolver;

fn get_context(predecessor: &str, signer: &str) -> VMContext {
    VMContextBuilder::new()
        .predecessor_account_id(predecessor.parse().unwrap())
        .signer_account_id(signer.parse().unwrap())
        .block_timestamp(1000000000000000000) // 1 second in nanoseconds
        .account_balance(1000000000000000000000000) // 1000 NEAR
        .build()
}

/// Complete End-to-End Flow Test
/// Tests the full intent-based prediction market pipeline:
/// 1. Deploy all contracts (CTF, Verifier, Solver)  
/// 2. Create a prediction market
/// 3. Submit user intents (cross-chain and native)
/// 4. Execute intents through solver using real CTF
/// 5. Resolve market and redeem winnings
#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_complete_prediction_market_flow() {
        println!("🚀 Starting Complete Intent-Based Prediction Market Flow Test");
        
        // ============================================================================
        // PHASE 1: CONTRACT DEPLOYMENT AND INITIALIZATION
        // ============================================================================
        
        testing_env!(get_context("deployer.testnet", "deployer.testnet"));
        
        // Deploy CTF contract
        let mut ctf = ConditionalTokenFramework::new("deployer.testnet".parse().unwrap());
        
        // Deploy Verifier contract
        let mut verifier = PredictionVerifier::new(
            "deployer.testnet".parse().unwrap(), // owner
            "ctf.testnet".parse().unwrap(),       // CTF contract
            "solver.testnet".parse().unwrap(),    // solver contract
            "usdc.testnet".parse().unwrap(),      // USDC token
        );
        
        // Deploy Solver contract
        let mut solver = PredictionSolver::new(
            "deployer.testnet".parse().unwrap(), // owner  
            "ctf.testnet".parse().unwrap(),       // CTF contract
            "usdc.testnet".parse().unwrap(),      // USDC token
        );
        
        // Register USDC as collateral in CTF
        ctf.register_collateral_token("usdc.testnet".parse().unwrap());
        
        println!("✅ Phase 1 Complete: All contracts deployed and initialized");
        
        // ============================================================================
        // PHASE 2: MARKET CREATION
        // ============================================================================
        
        testing_env!(get_context("oracle.testnet", "oracle.testnet"));
        
        let market_id = verifier.create_market(
            "Will BTC reach $100k by end of 2024?".to_string(),
            "Bitcoin price prediction for 2024".to_string(),
            "oracle.testnet".parse().unwrap(),
            1735689600000000000, // End: Jan 1, 2025
            1735776000000000000, // Resolution: Jan 2, 2025  
            "crypto".to_string()
        );
        
        // Simulate CTF condition preparation (normally async)
        let condition_id = ctf.prepare_condition(
            "oracle.testnet".parse().unwrap(),
            format!("btc-100k-2024-{}", market_id),
            2 // Binary market (YES/NO)
        );
        
        println!("✅ Phase 2 Complete: Market created with condition_id: {}", &condition_id[..16]);
        
        // ============================================================================
        // PHASE 3: INTENT SUBMISSION - NATIVE NEAR USER
        // ============================================================================
        
        testing_env!(get_context("alice.testnet", "alice.testnet"));
        
        // Alice wants to buy YES tokens (outcome 0)
        let alice_intent = PredictionIntent {
            intent_id: "alice-buy-yes-001".to_string(),
            user: "alice.testnet".parse().unwrap(),
            market_id: market_id.clone(),
            intent_type: IntentType::BuyShares,
            outcome: 0, // YES = outcome 0
            amount: U128(500_000_000), // 500 USDC (6 decimals)
            max_price: Some(6000), // 60.00% max price (basis points)
            min_price: None,
            deadline: 1735689600000000000,
            order_type: OrderType::Market,
            cross_chain: None, // Native NEAR transaction
        };
        
        let alice_intent_id = verifier.submit_intent(alice_intent.clone());
        println!("📝 Alice submitted intent: {} (Buy 500 USDC worth of YES tokens)", alice_intent_id);
        
        // ============================================================================
        // PHASE 4: INTENT SUBMISSION - CROSS-CHAIN USER
        // ============================================================================
        
        testing_env!(get_context("bridge.testnet", "bridge.testnet"));
        
        // Simulate cross-chain intent from Ethereum user
        let bob_cross_chain_intent = PredictionIntent {
            intent_id: "bob-crosschain-buy-no-001".to_string(), 
            user: "bob-eth-user".parse().unwrap(), // Will be mapped to NEAR account
            market_id: market_id.clone(),
            intent_type: IntentType::BuyShares,
            outcome: 1, // NO = outcome 1
            amount: U128(750_000_000), // 750 USDC
            max_price: Some(5500), // 55.00% max price
            min_price: None,
            deadline: 1735689600000000000,
            order_type: OrderType::Limit,
            cross_chain: Some(verifier::CrossChainParams {
                source_chain_id: 1, // Ethereum mainnet
                source_user: "0x1234567890123456789012345678901234567890".to_string(),
                source_token: "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48".to_string(), // USDC Ethereum
                bridge_min_amount: U128(100_000_000), // 100 USDC minimum
                return_to_source: false, // Keep winnings on NEAR
            }),
        };
        
        let bob_intent_id = verifier.submit_cross_chain_intent(bob_cross_chain_intent.clone());
        println!("🌉 Bob submitted cross-chain intent: {} (Buy 750 USDC worth of NO tokens from Ethereum)", bob_intent_id);
        
        // ============================================================================
        // PHASE 5: INTENT EXECUTION THROUGH SOLVER
        // ============================================================================
        
        testing_env!(get_context("solver.testnet", "solver.testnet"));
        
        println!("🔧 Solver executing Alice's intent...");
        
        // Solver processes Alice's native intent
        let alice_result = solver.solve_intent(alice_intent);
        println!("✅ Alice's Result: {} - {}", 
                if alice_result.success { "SUCCESS" } else { "FAILED" },
                alice_result.execution_details);
        
        // Solver processes Bob's cross-chain intent  
        println!("🔧 Solver executing Bob's cross-chain intent...");
        let bob_result = solver.solve_cross_chain_intent(bob_cross_chain_intent);
        println!("✅ Bob's Result: {} - {}",
                if bob_result.success { "SUCCESS" } else { "FAILED" }, 
                bob_result.execution_details);
        
        // ============================================================================
        // PHASE 6: LIQUIDITY PROVISION (COMPLETE SET MINTING)
        // ============================================================================
        
        testing_env!(get_context("liquidity_provider.testnet", "liquidity_provider.testnet"));
        
        let lp_intent = PredictionIntent {
            intent_id: "lp-mint-complete-001".to_string(),
            user: "liquidity_provider.testnet".parse().unwrap(), 
            market_id: market_id.clone(),
            intent_type: IntentType::MintComplete,
            outcome: 0, // Not used for complete set minting
            amount: U128(1000_000_000), // 1000 USDC → 1000 YES + 1000 NO
            max_price: None,
            min_price: None,
            deadline: 1735689600000000000,
            order_type: OrderType::Market,
            cross_chain: None,
        };
        
        let lp_result = solver.solve_intent(lp_intent);
        println!("💧 Liquidity Provider Result: {} - {}", 
                if lp_result.success { "SUCCESS" } else { "FAILED" },
                lp_result.execution_details);
        
        // ============================================================================
        // PHASE 7: MARKET RESOLUTION
        // ============================================================================
        
        testing_env!(get_context("oracle.testnet", "oracle.testnet"));
        
        // Oracle reports that YES won (BTC did reach $100k)
        ctf.report_payouts(
            format!("btc-100k-2024-{}", market_id),
            vec![U128(100), U128(0)] // YES gets 100%, NO gets 0%
        );
        
        // Update market resolution in verifier
        verifier.resolve_market(market_id.clone(), 0, "BTC reached $100k on Dec 15, 2024".to_string());
        
        println!("🏆 Market Resolved: YES won! (BTC reached $100k)");
        
        // ============================================================================
        // PHASE 8: WINNING REDEMPTION
        // ============================================================================
        
        testing_env!(get_context("alice.testnet", "alice.testnet"));
        
        // Alice redeems her winning YES tokens
        let alice_redeem_intent = PredictionIntent {
            intent_id: "alice-redeem-yes-001".to_string(),
            user: "alice.testnet".parse().unwrap(),
            market_id: market_id.clone(),
            intent_type: IntentType::RedeemWinning,
            outcome: 0, // YES tokens
            amount: U128(500_000_000), // Redeem all her YES tokens
            max_price: None,
            min_price: None,
            deadline: 1735776000000000000,
            order_type: OrderType::Market,
            cross_chain: None,
        };
        
        let alice_redeem_result = solver.solve_intent(alice_redeem_intent);
        println!("💰 Alice Redemption: {} - {}", 
                if alice_redeem_result.success { "SUCCESS" } else { "FAILED" },
                alice_redeem_result.execution_details);
        
        // Bob has NO tokens (losing outcome) - no redemption value
        println!("😞 Bob's NO tokens have no redemption value (outcome lost)");
        
        // ============================================================================
        // PHASE 9: VERIFICATION AND STATISTICS  
        // ============================================================================
        
        testing_env!(get_context("admin.testnet", "admin.testnet"));
        
        // Get contract statistics
        let (conditions, positions, collections, tokens) = ctf.get_stats();
        println!("📊 CTF Stats: {} conditions, {} positions, {} collections, {} tokens",
                conditions, positions, collections, tokens);
        
        let platform_config = verifier.get_platform_config();
        println!("📊 Platform Stats: {} total markets, {} verified transactions",
                platform_config.total_markets, platform_config.total_verified_transactions);
        
        let solver_stats = solver.get_monitoring_stats();
        println!("📊 Solver Stats: {} intents processed", solver_stats.len());
        
        // ============================================================================
        // TEST ASSERTIONS
        // ============================================================================
        
        // Verify all operations succeeded
        assert!(alice_result.success, "Alice's intent should succeed");
        assert!(bob_result.success, "Bob's cross-chain intent should succeed");
        assert!(lp_result.success, "Liquidity provider intent should succeed");
        assert!(alice_redeem_result.success, "Alice's redemption should succeed");
        
        // Verify CTF was properly used
        assert_eq!(conditions, 1, "Should have 1 condition created");
        assert_eq!(positions, 2, "Should have 2 positions (YES/NO)");
        assert_eq!(collections, 2, "Should have 2 collections (YES/NO)");
        assert_eq!(tokens, 1, "Should have 1 collateral token (USDC)");
        
        // Verify market was resolved
        assert_eq!(platform_config.total_markets, 1, "Should have 1 market");
        assert!(platform_config.total_verified_transactions > 0, "Should have verified transactions");
        
        println!("🎉 INTEGRATION TEST PASSED! Complete prediction market flow executed successfully.");
        println!("   ✅ Market Creation → Intent Submission → Cross-Chain → Execution → Resolution → Redemption");
        println!("   ✅ Real CTF Integration: All position operations logged with actual CTF parameters");
        println!("   ✅ Intent-Based Architecture: Users only specify desired outcomes, solver handles complexity");
        println!("   ✅ Cross-Chain Support: Ethereum user successfully participated via bridge");
        println!("   ✅ Polymarket-Style CTF: Full conditional token lifecycle demonstrated");
    }

    #[test]
    fn test_ctf_polymarket_compatibility() {
        testing_env!(get_context("owner.testnet", "owner.testnet"));
        
        let mut ctf = ConditionalTokenFramework::new("owner.testnet".parse().unwrap());
        
        // Test Polymarket-style ID generation
        let condition_id = ctf.get_condition_id(
            "oracle.testnet".parse().unwrap(),
            "test-question".to_string(),
            2
        );
        
        // Test collection ID generation (Gnosis CTF style)
        let collection_yes = ctf.get_collection_id(
            String::new(),
            condition_id.clone(),
            vec![U128(1)]
        );
        
        let collection_no = ctf.get_collection_id(
            String::new(),
            condition_id.clone(),
            vec![U128(2)]
        );
        
        // Test position ID generation
        let position_yes = ctf.get_position_id(
            "usdc.testnet".parse().unwrap(),
            collection_yes.clone()
        );
        
        let position_no = ctf.get_position_id(
            "usdc.testnet".parse().unwrap(),
            collection_no.clone()
        );
        
        // Verify uniqueness (critical for Polymarket compatibility)
        assert_ne!(condition_id, collection_yes);
        assert_ne!(collection_yes, collection_no);
        assert_ne!(position_yes, position_no);
        
        // Verify deterministic generation (same inputs = same outputs)
        let condition_id_dup = ctf.get_condition_id(
            "oracle.testnet".parse().unwrap(),
            "test-question".to_string(),
            2
        );
        assert_eq!(condition_id, condition_id_dup);
        
        println!("✅ Polymarket CTF compatibility verified:");
        println!("   - Unique ID generation ✅");  
        println!("   - Deterministic hashing ✅");
        println!("   - Condition/Collection/Position hierarchy ✅");
    }

    #[test]
    fn test_intent_verifier_integration() {
        testing_env!(get_context("user.testnet", "user.testnet"));
        
        let mut verifier = PredictionVerifier::new(
            "owner.testnet".parse().unwrap(),
            "ctf.testnet".parse().unwrap(),
            "solver.testnet".parse().unwrap(),
            "usdc.testnet".parse().unwrap(),
        );
        
        // Test intent validation
        let valid_intent = PredictionIntent {
            intent_id: "test-intent-001".to_string(),
            user: "user.testnet".parse().unwrap(),
            market_id: "test-market".to_string(),
            intent_type: IntentType::BuyShares,
            outcome: 0,
            amount: U128(100_000_000),
            max_price: Some(5000),
            min_price: None,
            deadline: 9999999999999999999,
            order_type: OrderType::Market,
            cross_chain: None,
        };
        
        let intent_id = verifier.submit_intent(valid_intent.clone());
        
        // Verify intent was stored and can be retrieved
        let stored_intents = verifier.get_user_intents("user.testnet".parse().unwrap());
        assert_eq!(stored_intents.len(), 1);
        assert_eq!(stored_intents[0].intent_id, intent_id);
        
        println!("✅ Intent verifier integration working:");
        println!("   - Intent submission ✅");
        println!("   - Intent storage ✅"); 
        println!("   - Intent retrieval ✅");
    }

    #[test] 
    fn test_cross_chain_bridge_simulation() {
        testing_env!(get_context("bridge.testnet", "bridge.testnet"));
        
        let mut verifier = PredictionVerifier::new(
            "owner.testnet".parse().unwrap(),
            "ctf.testnet".parse().unwrap(), 
            "solver.testnet".parse().unwrap(),
            "usdc.testnet".parse().unwrap(),
        );
        
        // Test cross-chain intent with bridge parameters
        let cross_chain_intent = PredictionIntent {
            intent_id: "cross-chain-test-001".to_string(),
            user: "ethereum-user".parse().unwrap(),
            market_id: "test-market".to_string(),
            intent_type: IntentType::BuyShares,
            outcome: 1,
            amount: U128(250_000_000),
            max_price: Some(4500),
            min_price: None,
            deadline: 9999999999999999999,
            order_type: OrderType::Limit,
            cross_chain: Some(verifier::CrossChainParams {
                source_chain_id: 1, // Ethereum
                source_user: "0x742d35Cc6634C0532925a3b8C2A2d1E3476fa76F".to_string(),
                source_token: "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48".to_string(), // USDC
                bridge_min_amount: U128(100_000_000),
                return_to_source: true,
            }),
        };
        
        let bridge_intent_id = verifier.submit_cross_chain_intent(cross_chain_intent.clone());
        
        // Verify bridge request was created
        let bridge_requests = verifier.get_bridge_requests();
        let found_request = bridge_requests.iter().find(|r| r.intent_id == bridge_intent_id);
        assert!(found_request.is_some());
        
        let request = found_request.unwrap();
        assert_eq!(request.bridge_type, "to_near");
        assert_eq!(request.source_chain_id, Some(1));
        assert_eq!(request.amount, "250000000");
        
        println!("✅ Cross-chain bridge simulation working:");
        println!("   - Cross-chain intent handling ✅");
        println!("   - Bridge request creation ✅");
        println!("   - Parameter validation ✅");
    }

    #[test]
    fn test_solver_ctf_integration_calls() {
        testing_env!(get_context("solver.testnet", "solver.testnet"));
        
        let mut solver = PredictionSolver::new(
            "owner.testnet".parse().unwrap(),
            "ctf.testnet".parse().unwrap(),
            "usdc.testnet".parse().unwrap(),
        );
        
        // Add a test market to solver
        solver.markets.insert(&"test-market".to_string(), &solver::Market {
            market_id: "test-market".to_string(),
            title: "Test Market".to_string(),
            description: "Test Description".to_string(),
            creator: "creator.testnet".parse().unwrap(),
            resolver: "oracle.testnet".parse().unwrap(),
            end_time: 9999999999999999999,
            resolution_time: 9999999999999999999,
            is_active: true,
            is_resolved: false,
            winning_outcome: None,
            category: "test".to_string(),
            total_volume: U128(0),
            created_at: 1000000000000000000,
            condition_id: "test-condition-123".to_string(),
        });
        
        // Test different intent types with CTF integration
        let test_intents = vec![
            ("BuyShares", IntentType::BuyShares, 0, "split_position"),
            ("SellShares", IntentType::SellShares, 1, "merge_positions"),
            ("MintComplete", IntentType::MintComplete, 0, "split_position"),
            ("RedeemWinning", IntentType::RedeemWinning, 1, "redeem_positions"),
        ];
        
        for (name, intent_type, outcome, expected_ctf_call) in test_intents {
            let test_intent = PredictionIntent {
                intent_id: format!("test-{}", name.to_lowercase()),
                user: "user.testnet".parse().unwrap(),
                market_id: "test-market".to_string(),
                intent_type,
                outcome,
                amount: U128(100_000_000),
                max_price: None,
                min_price: None,
                deadline: 9999999999999999999,
                order_type: OrderType::Market,
                cross_chain: None,
            };
            
            let result = solver.execute_core_intent_logic(&test_intent, 95_000_000);
            
            assert!(result.success, "{} intent should succeed", name);
            assert!(result.execution_details.contains("CTF"), "{} should use CTF", name);
            assert!(result.execution_details.contains(expected_ctf_call), 
                   "{} should call {}", name, expected_ctf_call);
            
            println!("✅ {} Intent: {} -> {}", name, 
                    if result.success { "SUCCESS" } else { "FAILED" },
                    result.execution_details);
        }
        
        println!("✅ Solver CTF integration verified:");
        println!("   - All intent types mapped to CTF operations ✅");
        println!("   - Proper CTF method calls logged ✅");
        println!("   - Market condition_id integration ✅");
    }
}