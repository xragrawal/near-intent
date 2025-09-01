#!/bin/bash

# 🧪 Simple Contract Method Testing
# Tests actual available methods in each contract

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

MASTER_ACCOUNT=""

echo -e "${BLUE}🧪 Testing Actual Contract Methods${NC}"
echo -e "${BLUE}====================================${NC}"

# Get master account
if [ -z "$1" ]; then
    echo -e "${BLUE}🔐 Enter your NEAR testnet account ID:${NC}"
    read -p "Account ID (e.g., yourname.testnet): " MASTER_ACCOUNT
else
    MASTER_ACCOUNT=$1
fi

echo -e "${GREEN}✅ Using master account: $MASTER_ACCOUNT${NC}"

# Test 1: Contract Deployment Status
echo -e "${YELLOW}[1/5] Testing contract deployment status...${NC}"
contracts=("ctf" "resolver" "monitor" "verifier" "solver")
for contract in "${contracts[@]}"; do
    if near state $contract.$MASTER_ACCOUNT &> /dev/null; then
        echo "✅ $contract.$MASTER_ACCOUNT - DEPLOYED"
    else
        echo "❌ $contract.$MASTER_ACCOUNT - NOT FOUND"
        exit 1
    fi
done

# Test 2: Verifier Contract Methods
echo -e "${YELLOW}[2/5] Testing verifier contract methods...${NC}"

# Test platform config (this method exists)
echo "Testing get_platform_config_summary..."
PLATFORM_CONFIG=$(near call verifier.$MASTER_ACCOUNT get_platform_config_summary '{}' --accountId $MASTER_ACCOUNT)
echo "Platform config: $PLATFORM_CONFIG"

# Test registered solvers
echo "Testing get_registered_solvers..."
SOLVERS=$(near call verifier.$MASTER_ACCOUNT get_registered_solvers '{}' --accountId $MASTER_ACCOUNT)
echo "Registered solvers: $SOLVERS"

# Test markets count
echo "Testing get_markets_count..."
MARKETS_COUNT=$(near call verifier.$MASTER_ACCOUNT get_markets_count '{}' --accountId $MASTER_ACCOUNT)
echo "Markets count: $MARKETS_COUNT"

echo -e "${GREEN}✅ Verifier methods tested${NC}"

# Test 3: Solver Contract Methods  
echo -e "${YELLOW}[3/5] Testing solver contract methods...${NC}"

# Test bridge fee (correct method name)
echo "Testing get_bridge_fee_bps..."
BRIDGE_FEE=$(near call solver.$MASTER_ACCOUNT get_bridge_fee_bps '{}' --accountId $MASTER_ACCOUNT)
echo "Bridge fee (bps): $BRIDGE_FEE"

# Test cross-chain status
echo "Testing is_cross_chain_enabled..."
CROSS_CHAIN_STATUS=$(near call solver.$MASTER_ACCOUNT is_cross_chain_enabled '{}' --accountId $MASTER_ACCOUNT)
echo "Cross-chain enabled: $CROSS_CHAIN_STATUS"

# Test processed intents count
echo "Testing get_processed_intents_count..."
PROCESSED_COUNT=$(near call solver.$MASTER_ACCOUNT get_processed_intents_count '{}' --accountId $MASTER_ACCOUNT)
echo "Processed intents: $PROCESSED_COUNT"

# Test active orders count
echo "Testing get_active_orders_count..."
ORDERS_COUNT=$(near call solver.$MASTER_ACCOUNT get_active_orders_count '{}' --accountId $MASTER_ACCOUNT)
echo "Active orders: $ORDERS_COUNT"

echo -e "${GREEN}✅ Solver methods tested${NC}"

# Test 4: Monitor Contract Methods
echo -e "${YELLOW}[4/5] Testing monitor contract methods...${NC}"

# Test bridge transaction monitoring
TEST_TX_HASH="test_$(date +%s)"
echo "Testing bridge transaction tracking..."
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
echo "Bridge tracking: $BRIDGE_RESULT"

# Test getting bridge status
echo "Testing get_bridge_status..."
BRIDGE_STATUS=$(near call monitor.$MASTER_ACCOUNT get_bridge_status \
    "{\"tx_hash\": \"$TEST_TX_HASH\"}" \
    --accountId $MASTER_ACCOUNT)
echo "Bridge status: $BRIDGE_STATUS"

echo -e "${GREEN}✅ Monitor methods tested${NC}"

# Test 5: Integration Test - Fee Calculation
echo -e "${YELLOW}[5/5] Testing cross-chain fee calculation...${NC}"

TEST_AMOUNT="100000000"  # 100 USDC (6 decimals)
echo "Testing calculate_cross_chain_fees with amount: $TEST_AMOUNT..."
FEE_CALC=$(near call solver.$MASTER_ACCOUNT calculate_cross_chain_fees \
    "{\"amount\": \"$TEST_AMOUNT\"}" \
    --accountId $MASTER_ACCOUNT)
echo "Fee calculation: $FEE_CALC"

echo -e "${GREEN}✅ Integration test complete${NC}"

# Summary
echo ""
echo -e "${BLUE}📊 Contract Methods Test Summary${NC}"
echo "=================================="
echo "Master Account: $MASTER_ACCOUNT"
echo ""
echo -e "${GREEN}🎉 All available contract methods tested successfully!${NC}"
echo ""
echo -e "${YELLOW}Available Methods Confirmed:${NC}"
echo "• Verifier: get_platform_config_summary, get_registered_solvers, get_markets_count"
echo "• Solver: get_bridge_fee_bps, is_cross_chain_enabled, get_processed_intents_count"
echo "• Monitor: start_bridge_transaction, get_bridge_status"
echo ""
echo -e "${YELLOW}Key Findings:${NC}"
echo "• Platform Config: $PLATFORM_CONFIG"
echo "• Registered Solvers: $SOLVERS" 
echo "• Bridge Fee: $BRIDGE_FEE bps"
echo "• Cross-chain: $CROSS_CHAIN_STATUS"
echo "• Markets: $MARKETS_COUNT"
echo "• Processed Intents: $PROCESSED_COUNT"
echo ""
echo -e "${YELLOW}Ready for full E2E testing!${NC}"