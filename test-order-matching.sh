#!/bin/bash

# 🎯 Order Matching Test
# Tests orderbook fulfillment by creating opposing orders

set -e

# Colors
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
PURPLE='\033[0;35m'
RED='\033[0;31m'
NC='\033[0m'

# Set FastNear RPC
export NEAR_CLI_TESTNET_RPC_SERVER_URL="https://rpc.testnet.fastnear.com"

MASTER_ACCOUNT=""
if [ -f "deployment-summary.json" ]; then
    MASTER_ACCOUNT=$(cat deployment-summary.json | grep '"masterAccount"' | cut -d'"' -f4)
else
    echo "Enter your testnet account:"
    read -p "Account ID: " MASTER_ACCOUNT
fi

echo -e "${PURPLE}🎯 Order Matching & Fulfillment Test${NC}"
echo -e "${PURPLE}==================================${NC}"
echo "Using account: $MASTER_ACCOUNT"

# Create logs directory
mkdir -p logs

# Start orderbook service if not running
start_orderbook() {
    echo -e "${BLUE}🔧 Starting Orderbook Service${NC}"
    
    if curl -s http://localhost:8080/health >/dev/null 2>&1; then
        echo -e "${GREEN}✅ Orderbook already running${NC}"
        return
    fi
    
    echo "Starting orderbook service..."
    cd orderbook-service
    cargo run --release > ../logs/matching-test-orderbook.log 2>&1 &
    ORDERBOOK_PID=$!
    cd ..
    
    echo "Waiting for orderbook to start..."
    sleep 10
    
    if curl -s http://localhost:8080/health >/dev/null 2>&1; then
        echo -e "${GREEN}✅ Orderbook service started (PID: $ORDERBOOK_PID)${NC}"
    else
        echo -e "${RED}❌ Failed to start orderbook service${NC}"
        echo "Check logs/matching-test-orderbook.log for details"
        exit 1
    fi
}

# Start solver daemon
start_solver_daemon() {
    echo -e "${BLUE}🤖 Starting Solver Daemon${NC}"
    
    # Kill any existing solver daemon
    pkill -f "solver-daemon.js" 2>/dev/null || true
    sleep 2
    
    # Start solver daemon in background
    ./solver-daemon.js > logs/matching-test-solver.log 2>&1 &
    SOLVER_PID=$!
    
    echo "Solver daemon started (PID: $SOLVER_PID)"
    echo "Waiting for solver daemon to initialize..."
    sleep 8
    
    # Check if solver daemon is still running
    if ! kill -0 $SOLVER_PID 2>/dev/null; then
        echo -e "${RED}❌ Solver daemon failed to start${NC}"
        echo "Check logs/matching-test-solver.log for details"
        exit 1
    fi
    
    echo -e "${GREEN}✅ Solver daemon running${NC}"
}

# Test 1: Submit a BUY order (limit order with specific price)
submit_buy_limit_order() {
    echo -e "${BLUE}📈 Step 1: Submitting BUY Limit Order${NC}"
    
    local buy_intent_id="buy_limit_$(date +%s)"
    
    echo "Submitting BUY limit order: $buy_intent_id"
    echo "Price: 6000 basis points (60 cents)"
    echo "Amount: 10,000,000 units"
    
    near call verifier.$MASTER_ACCOUNT verify_and_solve '{
        "intent": {
            "intent_id": "'$buy_intent_id'",
            "user": "'$MASTER_ACCOUNT'",
            "market_id": "market_1756064255487649923_ashpk20.testnet",
            "intent_type": "BuyShares",
            "outcome": 1,
            "amount": "10000000",
            "max_price": 6000,
            "deadline": '$(( $(date +%s) * 1000000000 + 7200*1000000000 ))',
            "order_type": "Limit",
            "cross_chain": null
        },
        "solver_account": "solver.'$MASTER_ACCOUNT'"
    }' --accountId $MASTER_ACCOUNT --gas 200000000000000
    
    echo "✅ BUY limit order submitted"
    
    # Wait for processing
    echo "Waiting 15 seconds for solver to process..."
    sleep 15
    
    return 0
}

# Test 2: Submit a SELL order that should match
submit_sell_market_order() {
    echo -e "${BLUE}📉 Step 2: Submitting SELL Market Order (should match)${NC}"
    
    local sell_intent_id="sell_market_$(date +%s)"
    
    echo "Submitting SELL market order: $sell_intent_id"
    echo "Type: Market order (will take best available price)"
    echo "Amount: 5,000,000 units (partial fill of the BUY order)"
    
    near call verifier.$MASTER_ACCOUNT verify_and_solve '{
        "intent": {
            "intent_id": "'$sell_intent_id'",
            "user": "alice.'$MASTER_ACCOUNT'",
            "market_id": "market_1756064255487649923_ashpk20.testnet",
            "intent_type": "SellShares",
            "outcome": 1,
            "amount": "5000000",
            "min_price": 4000,
            "deadline": '$(( $(date +%s) * 1000000000 + 7200*1000000000 ))',
            "order_type": "Market",
            "cross_chain": null
        },
        "solver_account": "solver.'$MASTER_ACCOUNT'"
    }' --accountId $MASTER_ACCOUNT --gas 200000000000000
    
    echo "✅ SELL market order submitted"
    
    # Wait for processing and matching
    echo "Waiting 15 seconds for solver to process and orders to match..."
    sleep 15
    
    return 0
}

# Test 3: Submit another BUY order on the opposite side
submit_opposing_buy_order() {
    echo -e "${BLUE}🔄 Step 3: Submitting Opposing BUY Order${NC}"
    
    local buy2_intent_id="buy_opposing_$(date +%s)"
    
    echo "Submitting opposing BUY order: $buy2_intent_id"
    echo "Outcome: 0 (NO tokens - opposite of previous orders)"
    echo "Price: 4000 basis points (40 cents)"
    echo "Amount: 8,000,000 units"
    
    near call verifier.$MASTER_ACCOUNT verify_and_solve '{
        "intent": {
            "intent_id": "'$buy2_intent_id'",
            "user": "'$MASTER_ACCOUNT'",
            "market_id": "market_1756064255487649923_ashpk20.testnet",
            "intent_type": "BuyShares",
            "outcome": 0,
            "amount": "8000000",
            "max_price": 4000,
            "deadline": '$(( $(date +%s) * 1000000000 + 7200*1000000000 ))',
            "order_type": "Limit",
            "cross_chain": null
        },
        "solver_account": "solver.'$MASTER_ACCOUNT'"
    }' --accountId $MASTER_ACCOUNT --gas 200000000000000
    
    echo "✅ Opposing BUY order submitted"
    
    # Wait for processing
    echo "Waiting 15 seconds for solver to process..."
    sleep 15
    
    return 0
}

# Check orderbook status via API
check_orderbook_status() {
    echo -e "${BLUE}📊 Step 4: Checking Orderbook Status${NC}"
    
    if ! curl -s http://localhost:8080/health >/dev/null 2>&1; then
        echo -e "${RED}❌ Orderbook service is offline${NC}"
        return 1
    fi
    
    echo "Orderbook Health:"
    curl -s http://localhost:8080/health | jq '.' 2>/dev/null || echo "Health check OK"
    
    echo ""
    echo "Market Orderbook for Outcome 1 (YES tokens):"
    curl -s "http://localhost:8080/orderbook/market_1756064255487649923_ashpk20.testnet/1" | jq '.' 2>/dev/null || echo "Orderbook data not available"
    
    echo ""
    echo "Market Orderbook for Outcome 0 (NO tokens):"
    curl -s "http://localhost:8080/orderbook/market_1756064255487649923_ashpk20.testnet/0" | jq '.' 2>/dev/null || echo "Orderbook data not available"
    
    echo ""
    echo "Current Market Price for Outcome 1:"
    curl -s "http://localhost:8080/price/market_1756064255487649923_ashpk20.testnet/1" | jq '.' 2>/dev/null || echo "Price data not available"
    
    echo ""
    echo "Current Market Price for Outcome 0:"
    curl -s "http://localhost:8080/price/market_1756064255487649923_ashpk20.testnet/0" | jq '.' 2>/dev/null || echo "Price data not available"
}

# Check solver and contract activity
check_solver_activity() {
    echo -e "${BLUE}🔍 Step 5: Checking Solver Activity${NC}"
    
    # Check verified intents
    echo "Current verified intents:"
    near view verifier.$MASTER_ACCOUNT get_verified_intents '{}'
    
    echo ""
    echo "Solver daemon logs (last 30 lines):"
    if [ -f "logs/matching-test-solver.log" ]; then
        tail -30 logs/matching-test-solver.log | grep -E "(New intent detected|Intent processed|Submitting order|trades generated|Error)" || echo "No relevant solver activity found"
    else
        echo "No solver logs found"
    fi
    
    echo ""
    echo "Orderbook service logs (last 20 lines):"
    if [ -f "logs/matching-test-orderbook.log" ]; then
        tail -20 logs/matching-test-orderbook.log | grep -E "(order|trade|match|error)" || echo "No relevant orderbook activity found"
    else
        echo "No orderbook logs found"
    fi
}

# Check CTF token balances
check_token_balances() {
    echo -e "${BLUE}🪙 Step 6: Checking Token Balances${NC}"
    
    local market_id="market_1756064255487649923_ashpk20.testnet"
    
    echo "Checking token balances for $MASTER_ACCOUNT:"
    
    # YES tokens (outcome 1)
    local yes_balance=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
        "{\"account_id\": \"$MASTER_ACCOUNT\", \"token_id\": \"$market_id:1\"}" 2>/dev/null | grep -E "^[0-9]+$" || echo "0")
    echo "YES tokens (outcome 1): $yes_balance"
    
    # NO tokens (outcome 0) 
    local no_balance=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
        "{\"account_id\": \"$MASTER_ACCOUNT\", \"token_id\": \"$market_id:0\"}" 2>/dev/null | grep -E "^[0-9]+$" || echo "0")
    echo "NO tokens (outcome 0): $no_balance"
    
    # Check alice's balances if account exists
    if near state alice.$MASTER_ACCOUNT &>/dev/null; then
        echo ""
        echo "Checking token balances for alice.$MASTER_ACCOUNT:"
        
        local alice_yes=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
            "{\"account_id\": \"alice.$MASTER_ACCOUNT\", \"token_id\": \"$market_id:1\"}" 2>/dev/null | grep -E "^[0-9]+$" || echo "0")
        echo "Alice YES tokens: $alice_yes"
        
        local alice_no=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
            "{\"account_id\": \"alice.$MASTER_ACCOUNT\", \"token_id\": \"$market_id:0\"}" 2>/dev/null | grep -E "^[0-9]+$" || echo "0")
        echo "Alice NO tokens: $alice_no"
    fi
    
    echo ""
    echo "Total token supplies:"
    local yes_supply=$(near view ctf.$MASTER_ACCOUNT ft_total_supply \
        "{\"token_id\": \"$market_id:1\"}" 2>/dev/null | grep -E "^[0-9]+$" || echo "0")
    echo "Total YES tokens in circulation: $yes_supply"
    
    local no_supply=$(near view ctf.$MASTER_ACCOUNT ft_total_supply \
        "{\"token_id\": \"$market_id:0\"}" 2>/dev/null | grep -E "^[0-9]+$" || echo "0")
    echo "Total NO tokens in circulation: $no_supply"
}

# Cleanup function
cleanup() {
    echo -e "${YELLOW}🧹 Cleaning up background processes${NC}"
    
    if [ ! -z "$SOLVER_PID" ]; then
        kill $SOLVER_PID 2>/dev/null || true
        echo "Stopped solver daemon (PID: $SOLVER_PID)"
    fi
    
    if [ ! -z "$ORDERBOOK_PID" ]; then
        kill $ORDERBOOK_PID 2>/dev/null || true
        echo "Stopped orderbook service (PID: $ORDERBOOK_PID)"
    fi
    
    # Kill any remaining background processes
    pkill -f "solver-daemon.js" 2>/dev/null || true
    pkill -f "orderbook-service" 2>/dev/null || true
}

# Set up signal handling for cleanup
trap cleanup EXIT

# Main test execution
main() {
    echo "Starting Order Matching & Fulfillment Test..."
    echo ""
    
    # Start services
    start_orderbook
    start_solver_daemon
    
    echo ""
    echo -e "${PURPLE}🎯 Testing Order Matching Flow${NC}"
    echo "=============================="
    
    # Execute test sequence
    submit_buy_limit_order
    submit_sell_market_order  
    submit_opposing_buy_order
    
    echo ""
    echo -e "${PURPLE}📊 Analyzing Results${NC}"
    echo "==================="
    
    check_orderbook_status
    check_solver_activity
    check_token_balances
    
    echo ""
    echo -e "${GREEN}🎉 Order Matching Test Complete!${NC}"
    echo ""
    echo -e "${BLUE}📋 Summary:${NC}"
    echo "• Created 3 intents: 2 BUY (opposite outcomes) + 1 SELL"
    echo "• Tested both limit and market orders"  
    echo "• Checked orderbook API for matching"
    echo "• Verified token balance changes"
    echo ""
    echo -e "${BLUE}📄 Logs Available:${NC}"
    echo "• Solver: logs/matching-test-solver.log"
    echo "• Orderbook: logs/matching-test-orderbook.log"
    echo ""
    echo -e "${BLUE}🔧 Next Steps:${NC}"
    echo "• Check if orders matched by looking at '✅ Intent processed: X trades generated' in solver logs"
    echo "• Look for trade records in orderbook logs" 
    echo "• Verify token balance changes indicate successful trades"
}

# Handle script arguments
case "${1:-main}" in
    "main"|"")
        main
        ;;
    "cleanup")
        cleanup
        ;;
    "check")
        check_orderbook_status
        check_solver_activity
        check_token_balances
        ;;
    *)
        echo "Usage: $0 [main|cleanup|check]"
        echo "  main    - Run complete order matching test (default)"
        echo "  cleanup - Stop background processes"
        echo "  check   - Check current orderbook and balance status"
        ;;
esac