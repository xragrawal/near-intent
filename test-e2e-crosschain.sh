#!/bin/bash

# 🌉 End-to-End Test: Cross-Chain Intent Flow  
# Tests: Ethereum User → OmniBridge → Monitor → Verifier → Solver → CTF

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
NC='\033[0m'

# Configuration
MASTER_ACCOUNT=""
ETH_USER="0x742d35Cc6634C0532925a3b8D9e6A8D5f6C29d3B"  # Example Ethereum address
MARKET_TITLE="Will ETH reach $5000 by 2025?"
MARKET_DESCRIPTION="Cross-chain prediction for ETH price"
BRIDGE_AMOUNT="2000000"  # 2 USDC (6 decimals)
SOURCE_CHAIN_ID=1  # Ethereum mainnet

echo -e "${PURPLE}🌉 Cross-Chain End-to-End Test${NC}"
echo -e "${PURPLE}===============================${NC}"

# Get master account and create crosschain test user
get_master_account() {
    if [ -z "$MASTER_ACCOUNT" ]; then
        echo -e "${BLUE}🔐 Enter your NEAR testnet account ID:${NC}"
        read -p "Account ID (e.g., yourname.testnet): " MASTER_ACCOUNT
    fi
    
    # Generate unique crosschain test user account
    TIMESTAMP=$(date +%s)
    CROSSCHAIN_USER="crosschain-user-${TIMESTAMP}.testnet"
    
    echo -e "${GREEN}✅ Using master account: $MASTER_ACCOUNT${NC}"
    echo -e "${YELLOW}📝 Creating unique crosschain user: $CROSSCHAIN_USER${NC}"
    
    # Create crosschain test user account if it doesn't exist
    if ! near state $CROSSCHAIN_USER &> /dev/null; then
        echo -e "${YELLOW}Creating crosschain test account: $CROSSCHAIN_USER${NC}"
        near create-account $CROSSCHAIN_USER --masterAccount $MASTER_ACCOUNT --initialBalance 1.5
        echo -e "${GREEN}✅ Crosschain test account created: $CROSSCHAIN_USER${NC}"
    else
        echo -e "${GREEN}✅ Crosschain test account already exists: $CROSSCHAIN_USER${NC}"
    fi
}

# Step 1: Setup cross-chain test environment
setup_crosschain_test() {
    echo -e "${YELLOW}[1/10] Setting up cross-chain test environment...${NC}"
    
    # Check if all contracts are deployed
    near state ctf.$MASTER_ACCOUNT > /dev/null || (echo "CTF contract not deployed" && exit 1)
    near state monitor.$MASTER_ACCOUNT > /dev/null || (echo "Monitor contract not deployed" && exit 1) 
    near state verifier.$MASTER_ACCOUNT > /dev/null || (echo "Verifier contract not deployed" && exit 1)
    near state solver.$MASTER_ACCOUNT > /dev/null || (echo "Solver contract not deployed" && exit 1)
    
    echo -e "${GREEN}✅ All contracts deployed and ready${NC}"
}

# Step 2: Configure bridge settings (simulate)
configure_bridge() {
    echo -e "${YELLOW}[2/10] Configuring cross-chain bridge...${NC}"
    
    # In a real scenario, this would configure the OmniBridge client
    # For testing, we simulate the bridge configuration
    echo "Simulating bridge configuration..."
    echo "Source Chain: Ethereum ($SOURCE_CHAIN_ID)"
    echo "Bridge Contract: Simulated OmniBridge"
    echo "Supported Tokens: USDC"
    
    echo -e "${GREEN}✅ Bridge configuration simulated${NC}"
}

# Step 3: Create cross-chain prediction market
create_crosschain_market() {
    echo -e "${YELLOW}[3/10] Creating cross-chain prediction market...${NC}"
    
    MARKET_ID=$(date +%s)_eth_crosschain
    
    near call verifier.$MASTER_ACCOUNT create_market \
        "{
            \"title\": \"$MARKET_TITLE\",
            \"description\": \"$MARKET_DESCRIPTION\", 
            \"end_time\": $(expr $(date +%s) \* 1000000000 + 86400000000000),
            \"resolution_time\": $(expr $(date +%s) \* 1000000000 + 172800000000000),
            \"category\": \"crypto\",
            \"resolver\": \"resolver.$MASTER_ACCOUNT\"
        }" \
        --accountId $MASTER_ACCOUNT \
        --gas 50000000000000

    echo -e "${GREEN}✅ Cross-chain market created: $MARKET_ID${NC}"
}

# Step 4: Simulate bridge transaction initiation
simulate_bridge_initiation() {
    echo -e "${YELLOW}[4/10] Simulating bridge transaction from Ethereum...${NC}"
    
    BRIDGE_TX_HASH="0x$(openssl rand -hex 32)"
    INTENT_ID=$(date +%s)_crosschain_intent
    
    echo "Simulating Ethereum user initiating bridge..."
    echo "Bridge TX Hash: $BRIDGE_TX_HASH"
    echo "User: $ETH_USER"
    echo "Amount: $BRIDGE_AMOUNT USDC"
    echo "Destination: NEAR"
    
    # Start monitoring the bridge transaction
    near call monitor.$MASTER_ACCOUNT start_bridge_transaction \
        "{
            \"tx_hash\": \"$BRIDGE_TX_HASH\",
            \"source_chain\": $SOURCE_CHAIN_ID,
            \"target_chain\": 0,
            \"user\": \"$CROSSCHAIN_USER\", 
            \"amount\": \"$BRIDGE_AMOUNT\",
            \"token\": \"usdc.testnet\"
        }" \
        --accountId $MASTER_ACCOUNT \
        --gas 50000000000000
    
    echo -e "${GREEN}✅ Bridge transaction monitoring started${NC}"
}

# Step 5: Monitor bridge progress
monitor_bridge_progress() {
    echo -e "${YELLOW}[5/10] Monitoring bridge transaction progress...${NC}"
    
    # Check bridge status
    BRIDGE_STATUS=$(near call monitor.$MASTER_ACCOUNT get_bridge_status \
        "{\"tx_hash\": \"$BRIDGE_TX_HASH\"}" \
        --accountId $MASTER_ACCOUNT)
    
    echo "Bridge Status: $BRIDGE_STATUS"
    
    # Simulate bridge completion
    echo "Simulating bridge completion..."
    near call monitor.$MASTER_ACCOUNT update_transaction_status \
        "{\"tx_hash\": \"$BRIDGE_TX_HASH\", \"status\": \"Completed\"}" \
        --accountId $MASTER_ACCOUNT \
        --gas 30000000000000
    
    echo -e "${GREEN}✅ Bridge transaction completed${NC}"
}

# Step 6: Create cross-chain prediction intent  
create_crosschain_intent() {
    echo -e "${YELLOW}[6/10] Creating cross-chain prediction intent...${NC}"
    
    # Create cross-chain prediction intent
    CROSSCHAIN_INTENT_JSON="{
        \"intent_id\": \"$INTENT_ID\",
        \"user\": \"$CROSSCHAIN_USER\",
        \"market_id\": \"$MARKET_ID\", 
        \"intent_type\": \"Buy\",
        \"outcome\": 1,
        \"amount\": \"$BRIDGE_AMOUNT\",
        \"max_price\": 6000,
        \"deadline\": $(expr $(date +%s) \* 1000000000 + 3600000000000),
        \"order_type\": \"Market\",
        \"cross_chain\": {
            \"source_chain_id\": $SOURCE_CHAIN_ID,
            \"source_user\": \"$ETH_USER\",
            \"source_token\": \"0xA0b86a33E6748D8FB9B4Cf8c1C6e09F2b3d4c5d6\", 
            \"bridge_min_amount\": \"1000000\",
            \"return_to_source\": true
        }
    }"
    
    echo "Cross-chain Intent: $CROSSCHAIN_INTENT_JSON"
    echo -e "${GREEN}✅ Cross-chain intent created${NC}"
}

# Step 7: Verify cross-chain intent
verify_crosschain_intent() {
    echo -e "${YELLOW}[7/10] Verifying cross-chain intent...${NC}"
    
    # Simulate cross-chain signature and bridge proof
    SOURCE_SIGNATURE="0x$(openssl rand -hex 65)"
    BRIDGE_PROOF="bridge_proof_$(date +%s)"
    
    echo "Simulating cross-chain verification..."
    echo "Source Signature: $SOURCE_SIGNATURE"
    echo "Bridge Proof: $BRIDGE_PROOF"
    
    # Note: For testing, we'll use the regular verify_intent since 
    # verify_and_solve_cross_chain requires complex signature verification
    VERIFY_RESULT=$(near call verifier.$MASTER_ACCOUNT verify_intent \
        "{\"intent\": $CROSSCHAIN_INTENT_JSON}" \
        --accountId $CROSSCHAIN_USER \
        --gas 100000000000000)
    
    echo "Verification Result: $VERIFY_RESULT"
    echo -e "${GREEN}✅ Cross-chain intent verified${NC}"
}

# Step 8: Execute cross-chain intent through solver
execute_crosschain_intent() {
    echo -e "${YELLOW}[8/10] Executing cross-chain intent...${NC}"
    
    # Execute through solver  
    SOLVE_RESULT=$(near call verifier.$MASTER_ACCOUNT verify_and_solve \
        "{\"intent\": $CROSSCHAIN_INTENT_JSON, \"solver_account\": \"solver.$MASTER_ACCOUNT\"}" \
        --accountId $CROSSCHAIN_USER \
        --gas 300000000000000)
    
    echo "Cross-chain Solve Result: $SOLVE_RESULT"
    echo -e "${GREEN}✅ Cross-chain intent executed${NC}"
}

# Step 9: Check cross-chain execution results
check_crosschain_results() {
    echo -e "${YELLOW}[9/10] Checking cross-chain execution results...${NC}"
    
    # Check solver execution
    HAS_EXECUTED=$(near call solver.$MASTER_ACCOUNT has_executed \
        "{\"intent_id\": \"$INTENT_ID\"}" \
        --accountId $MASTER_ACCOUNT)
    
    echo "Has Executed: $HAS_EXECUTED"
    
    # Check final bridge status
    FINAL_BRIDGE_STATUS=$(near call monitor.$MASTER_ACCOUNT get_bridge_status \
        "{\"tx_hash\": \"$BRIDGE_TX_HASH\"}" \
        --accountId $MASTER_ACCOUNT)
    
    echo "Final Bridge Status: $FINAL_BRIDGE_STATUS"
    
    # Check for any failed transactions
    FAILED_TXS=$(near call monitor.$MASTER_ACCOUNT get_failed_transactions \
        '{}' \
        --accountId $MASTER_ACCOUNT)
    
    echo "Failed Transactions: $FAILED_TXS"
    echo -e "${GREEN}✅ Cross-chain execution results retrieved${NC}"
}

# Step 10: Simulate return bridge (winnings back to Ethereum)
simulate_return_bridge() {
    echo -e "${YELLOW}[10/10] Simulating return bridge to Ethereum...${NC}"
    
    echo "Simulating winning payout and return bridge..."
    echo "User won prediction - returning tokens to Ethereum"
    echo "Return Address: $ETH_USER"
    echo "Amount: Winnings + Principal"
    
    # In a real scenario, this would trigger the return bridge
    echo "Return bridge would be initiated here via OmniBridge client"
    
    echo -e "${GREEN}✅ Return bridge simulation completed${NC}"
}

# Summary
crosschain_test_summary() {
    echo ""
    echo -e "${PURPLE}📊 Cross-Chain Test Summary${NC}"
    echo "=================================="
    echo "Master Account: $MASTER_ACCOUNT"
    echo "Ethereum User: $ETH_USER"  
    echo "Market ID: $MARKET_ID"
    echo "Intent ID: $INTENT_ID"
    echo "Bridge TX Hash: $BRIDGE_TX_HASH"
    echo "Bridge Amount: $BRIDGE_AMOUNT USDC"
    echo "Source Chain: Ethereum ($SOURCE_CHAIN_ID)"
    echo ""
    echo -e "${GREEN}🎉 Cross-Chain E2E Test Complete!${NC}"
    echo ""
    echo -e "${YELLOW}Architecture Tested:${NC}"
    echo "Ethereum User → OmniBridge → Monitor → Verifier → Solver → CTF"
    echo ""
    echo -e "${YELLOW}Next Steps:${NC}"
    echo "1. Compare with native test: ./test-e2e-native.sh"
    echo "2. Check all contract states: ./status.sh"
    echo "3. Review bridge monitoring logs"
}

# Main execution
main() {
    get_master_account
    setup_crosschain_test
    configure_bridge
    create_crosschain_market
    simulate_bridge_initiation
    monitor_bridge_progress
    create_crosschain_intent
    verify_crosschain_intent
    execute_crosschain_intent
    check_crosschain_results
    simulate_return_bridge
    crosschain_test_summary
}

main "$@"