#!/bin/bash

# 🧪 Simple End-to-End Test: Contract Integration
# Tests basic contract functionality without complex market setup

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Configuration
MASTER_ACCOUNT=""
TEST_USER="alice.testnet"

echo -e "${BLUE}🧪 Simple Contract Integration Test${NC}"
echo -e "${BLUE}===================================${NC}"

# Get master account
get_master_account() {
    if [ -z "$MASTER_ACCOUNT" ]; then
        echo -e "${BLUE}🔐 Enter your NEAR testnet account ID:${NC}"
        read -p "Account ID (e.g., yourname.testnet): " MASTER_ACCOUNT
    fi
    echo -e "${GREEN}✅ Using master account: $MASTER_ACCOUNT${NC}"
}

# Step 1: Test contract deployment status
test_deployment() {
    echo -e "${YELLOW}[1/6] Testing contract deployment...${NC}"
    
    local contracts=("ctf" "resolver" "monitor" "verifier" "solver")
    
    for contract in "${contracts[@]}"; do
        if near state $contract.$MASTER_ACCOUNT &> /dev/null; then
            echo "✅ $contract.$MASTER_ACCOUNT - DEPLOYED"
        else
            echo "❌ $contract.$MASTER_ACCOUNT - NOT FOUND"
            exit 1
        fi
    done
    
    echo -e "${GREEN}✅ All contracts are deployed${NC}"
}

# Step 2: Test solver registration
test_solver_registration() {
    echo -e "${YELLOW}[2/6] Testing solver registration...${NC}"
    
    # Check if solver is registered
    IS_REGISTERED=$(near call verifier.$MASTER_ACCOUNT is_solver_registered \
        "{\"solver\": \"solver.$MASTER_ACCOUNT\"}" \
        --accountId $MASTER_ACCOUNT)
    
    echo "Solver registration status: $IS_REGISTERED"
    
    # Get all registered solvers
    REGISTERED_SOLVERS=$(near call verifier.$MASTER_ACCOUNT get_registered_solvers \
        '{}' \
        --accountId $MASTER_ACCOUNT)
    
    echo "All registered solvers: $REGISTERED_SOLVERS"
    echo -e "${GREEN}✅ Solver registration tested${NC}"
}

# Step 3: Test platform configuration
test_platform_config() {
    echo -e "${YELLOW}[3/6] Testing platform configuration...${NC}"
    
    # Get platform config
    PLATFORM_CONFIG=$(near call verifier.$MASTER_ACCOUNT get_platform_config_summary \
        '{}' \
        --accountId $MASTER_ACCOUNT)
    
    echo "Platform configuration: $PLATFORM_CONFIG"
    
    # Check solver fee
    SOLVER_FEE=$(near call solver.$MASTER_ACCOUNT get_fee \
        '{}' \
        --accountId $MASTER_ACCOUNT)
    
    echo "Solver fee: $SOLVER_FEE"
    echo -e "${GREEN}✅ Platform configuration tested${NC}"
}

# Step 4: Test bridge monitoring (basic)
test_bridge_monitoring() {
    echo -e "${YELLOW}[4/6] Testing bridge monitoring...${NC}"
    
    TEST_TX_HASH="test_tx_$(date +%s)"
    
    # Test bridge transaction tracking
    BRIDGE_RESULT=$(near call monitor.$MASTER_ACCOUNT start_bridge_transaction \
        "{
            \"tx_hash\": \"$TEST_TX_HASH\",
            \"source_chain\": 1,
            \"target_chain\": 0,
            \"user\": \"test-user.testnet\",
            \"amount\": \"1000000\",
            \"token\": \"usdc.testnet\"
        }" \
        --accountId $MASTER_ACCOUNT \
        --gas 50000000000000)
    
    echo "Bridge tracking result: $BRIDGE_RESULT"
    
    # Check bridge status
    BRIDGE_STATUS=$(near call monitor.$MASTER_ACCOUNT get_bridge_status \
        "{\"tx_hash\": \"$TEST_TX_HASH\"}" \
        --accountId $MASTER_ACCOUNT)
    
    echo "Bridge status: $BRIDGE_STATUS"
    echo -e "${GREEN}✅ Bridge monitoring tested${NC}"
}

# Step 5: Test basic intent validation (without market)
test_intent_validation() {
    echo -e "${YELLOW}[5/6] Testing basic intent validation...${NC}"
    
    INTENT_ID="test_intent_$(date +%s)"
    
    # Create a basic intent structure for testing
    BASIC_INTENT="{
        \"intent_id\": \"$INTENT_ID\",
        \"user\": \"$TEST_USER\",
        \"market_id\": \"test_market\",
        \"intent_type\": \"BuyShares\",
        \"outcome\": 1,
        \"amount\": \"1000000\",
        \"max_price\": 5000,
        \"min_price\": null,
        \"deadline\": $(expr $(date +%s) \* 1000000000 + 3600000000000),
        \"order_type\": \"Market\",
        \"cross_chain\": null
    }"
    
    echo "Test intent: $BASIC_INTENT"
    
    # Test intent verification (may fail due to missing market, but tests the contract)
    echo "Testing intent verification (may fail due to missing market - that's expected)..."
    near call verifier.$MASTER_ACCOUNT verify_intent \
        "$BASIC_INTENT" \
        --accountId $TEST_USER \
        --gas 100000000000000 || echo "⚠️ Intent verification failed (expected without valid market)"
    
    echo -e "${GREEN}✅ Intent validation interface tested${NC}"
}

# Step 6: Test cross-contract calls capability
test_cross_contract_calls() {
    echo -e "${YELLOW}[6/6] Testing cross-contract call capability...${NC}"
    
    # Test if solver can be called directly
    SOLVER_EXECUTION_TEST=$(near call solver.$MASTER_ACCOUNT has_executed \
        "{\"intent_id\": \"nonexistent_intent\"}" \
        --accountId $MASTER_ACCOUNT)
    
    echo "Solver execution check: $SOLVER_EXECUTION_TEST"
    
    # Test monitor transaction updates
    near call monitor.$MASTER_ACCOUNT update_transaction_status \
        "{\"tx_hash\": \"test_tx_$(date +%s)\", \"status\": \"Failed\"}" \
        --accountId $MASTER_ACCOUNT \
        --gas 30000000000000 || echo "⚠️ Status update failed (expected for non-existent tx)"
    
    echo -e "${GREEN}✅ Cross-contract capabilities tested${NC}"
}

# Summary
test_summary() {
    echo ""
    echo -e "${BLUE}📊 Simple Integration Test Summary${NC}"
    echo "=================================="
    echo "Master Account: $MASTER_ACCOUNT"
    echo ""
    echo -e "${GREEN}🎉 Basic Integration Test Complete!${NC}"
    echo ""
    echo -e "${YELLOW}Contracts Tested:${NC}"
    echo "• CTF: Deployment verified ✅"
    echo "• Resolver: Deployment verified ✅" 
    echo "• Monitor: Bridge tracking tested ✅"
    echo "• Verifier: Solver registration tested ✅"
    echo "• Solver: Fee configuration tested ✅"
    echo ""
    echo -e "${YELLOW}Next Steps:${NC}"
    echo "1. Create test markets manually if needed"
    echo "2. Run full E2E tests after market setup"
    echo "3. Monitor contract states with ./status.sh"
}

# Main execution
main() {
    get_master_account
    test_deployment
    test_solver_registration
    test_platform_config
    test_bridge_monitoring
    test_intent_validation
    test_cross_contract_calls
    test_summary
}

main "$@"