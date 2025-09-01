#!/bin/bash

# 🎯 End-to-End Intent Flow Testing
# Tests: Intent Creation → Solver Processing → Orderbook → CTF Settlement

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
NC='\033[0m'

# Set FastNear RPC to avoid rate limits
export NEAR_CLI_TESTNET_RPC_SERVER_URL="https://rpc.testnet.fastnear.com"

echo -e "${PURPLE}🎯 Intent Flow End-to-End Testing${NC}"
echo -e "${PURPLE}=================================${NC}"

MASTER_ACCOUNT=""
TEST_USER="alice"

# Rate limiting function
rate_limit() {
    local delay=${1:-2}
    echo "⏳ Rate limiting: waiting ${delay}s..."
    sleep $delay
}

# Get account info
get_accounts() {
    if [ -f "deployment-summary.json" ]; then
        MASTER_ACCOUNT=$(cat deployment-summary.json | grep '"masterAccount"' | cut -d'"' -f4)
        echo -e "${GREEN}✅ Found deployment: $MASTER_ACCOUNT${NC}"
    else
        echo -e "${BLUE}Enter your testnet account:${NC}"
        read -p "Account ID: " MASTER_ACCOUNT
    fi
    
    TEST_USER_ACCOUNT="$TEST_USER.$MASTER_ACCOUNT"
}

# Ensure all required contracts are deployed
check_deployments() {
    echo -e "${BLUE}🔍 Checking Contract Deployments${NC}"
    
    local required_contracts=("verifier" "solver" "ctf" "resolver")
    local missing_contracts=()
    
    for contract in "${required_contracts[@]}"; do
        if ! near state "$contract.$MASTER_ACCOUNT" &> /dev/null; then
            missing_contracts+=("$contract")
        else
            echo -e "${GREEN}✅ $contract.$MASTER_ACCOUNT deployed${NC}"
        fi
        rate_limit 1
    done
    
    if [ ${#missing_contracts[@]} -ne 0 ]; then
        echo -e "${RED}❌ Missing contracts: ${missing_contracts[*]}${NC}"
        echo "Please run ./deploy.sh first"
        exit 1
    fi
    
    echo -e "${GREEN}✅ All required contracts are deployed${NC}"
}

# Start the solver daemon in background
start_solver_daemon() {
    echo -e "${BLUE}🤖 Starting Solver Daemon${NC}"
    
    # Kill any existing solver daemon
    pkill -f "solver-daemon.js" || true
    
    # Start solver daemon in background
    ./solver-daemon.js > logs/intent-test-solver.log 2>&1 &
    SOLVER_PID=$!
    
    echo "Solver daemon started with PID: $SOLVER_PID"
    echo "Waiting for solver daemon to initialize..."
    sleep 5
    
    # Check if solver daemon is still running
    if ! kill -0 $SOLVER_PID 2>/dev/null; then
        echo -e "${RED}❌ Solver daemon failed to start${NC}"
        echo "Check logs/intent-test-solver.log for details"
        exit 1
    fi
    
    echo -e "${GREEN}✅ Solver daemon running${NC}"
}

# Check if orderbook service is running
check_orderbook() {
    echo -e "${BLUE}🔧 Checking Orderbook Service${NC}"
    
    if curl -s http://localhost:8080/health >/dev/null 2>&1; then
        echo -e "${GREEN}✅ Orderbook service is online${NC}"
    else
        echo -e "${YELLOW}⚠️  Orderbook service appears to be offline${NC}"
        echo "Starting orderbook service..."
        
        # Try to start orderbook service
        cd orderbook-service
        cargo run --release > ../logs/intent-test-orderbook.log 2>&1 &
        ORDERBOOK_PID=$!
        cd ..
        
        echo "Waiting for orderbook to start..."
        sleep 10
        
        if curl -s http://localhost:8080/health >/dev/null 2>&1; then
            echo -e "${GREEN}✅ Orderbook service started${NC}"
        else
            echo -e "${RED}❌ Failed to start orderbook service${NC}"
            echo "Check logs/intent-test-orderbook.log for details"
        fi
    fi
}

# Create a test market for our intents
create_test_market() {
    echo -e "${BLUE}📊 Creating Test Market${NC}"
    
    local market_args='{
        "title": "Intent Flow Test Market", 
        "description": "Test market for end-to-end intent flow testing",
        "end_time": '$(( $(date +%s) * 1000000000 + 7*24*3600*1000000000 ))',
        "resolution_time": '$(( $(date +%s) * 1000000000 + 8*24*3600*1000000000 ))',
        "category": "test",
        "resolver": "'$MASTER_ACCOUNT'"
    }'
    
    echo "Creating market with args: $market_args"
    
    local market_output=$(near call verifier.$MASTER_ACCOUNT create_market \
        "$market_args" \
        --accountId $MASTER_ACCOUNT \
        --gas 100000000000000 2>&1)
    
    rate_limit 3
    
    # Extract market ID from output
    TEST_MARKET_ID=$(echo "$market_output" | grep -o 'market_[^"]*' | head -1)
    
    if [ -z "$TEST_MARKET_ID" ]; then
        echo -e "${RED}❌ Failed to extract market ID${NC}"
        echo "Market creation output: $market_output"
        exit 1
    fi
    
    echo -e "${GREEN}✅ Created test market: $TEST_MARKET_ID${NC}"
    
    # Verify market exists
    echo "Verifying market creation..."
    near view verifier.$MASTER_ACCOUNT get_market "{\"market_id\": \"$TEST_MARKET_ID\"}"
    rate_limit 1
}

# Register solver if not already registered
ensure_solver_registered() {
    echo -e "${BLUE}🔧 Ensuring Solver Registration${NC}"
    
    local is_registered=$(near view verifier.$MASTER_ACCOUNT is_solver_registered \
        "{\"solver\": \"solver.$MASTER_ACCOUNT\"}" 2>/dev/null | grep -E "^(true|false)$" | head -1)
    
    rate_limit 1
    
    if [ "$is_registered" = "true" ]; then
        echo -e "${GREEN}✅ Solver already registered${NC}"
    else
        echo "Registering solver..."
        near call verifier.$MASTER_ACCOUNT register_solver \
            "{\"solver\": \"solver.$MASTER_ACCOUNT\"}" \
            --accountId $MASTER_ACCOUNT \
            --gas 30000000000000
        
        rate_limit 2
        echo -e "${GREEN}✅ Solver registered${NC}"
    fi
}

# Test 1: Submit a simple BUY intent
test_buy_intent() {
    echo -e "${BLUE}🎯 Test 1: BUY Intent Flow${NC}"
    
    local intent_id="buy_test_$(date +%s)"
    local intent_args='{
        "intent": {
            "intent_id": "'$intent_id'",
            "user": "'$TEST_USER_ACCOUNT'",
            "market_id": "'$TEST_MARKET_ID'",
            "intent_type": "BuyShares",
            "outcome": 1,
            "amount": "50000000",
            "max_price": 7500,
            "min_price": null,
            "deadline": '$(( $(date +%s) * 1000000000 + 3600*1000000000 ))',
            "order_type": "Market",
            "cross_chain": null
        },
        "solver_account": "solver.'$MASTER_ACCOUNT'"
    }'
    
    echo "Submitting BUY intent: $intent_id"
    echo "Intent args: $intent_args"
    
    # Submit intent via verifier
    local result=$(near call verifier.$MASTER_ACCOUNT verify_and_solve \
        "$intent_args" \
        --accountId $TEST_USER_ACCOUNT \
        --gas 200000000000000 2>&1)
    
    echo "Intent submission result:"
    echo "$result"
    
    rate_limit 3
    
    # Check if intent was added to verified intents
    echo "Checking verified intents..."
    local verified_intents=$(near view verifier.$MASTER_ACCOUNT get_verified_intents '{}')
    echo "Verified intents: $verified_intents"
    
    rate_limit 2
    
    # Wait for solver daemon to process
    echo "Waiting for solver daemon to process intent..."
    sleep 10
    
    echo -e "${GREEN}✅ BUY intent test completed${NC}"
}

# Test 2: Submit a SELL intent to create matching
test_sell_intent() {
    echo -e "${BLUE}🎯 Test 2: SELL Intent Flow${NC}"
    
    local intent_id="sell_test_$(date +%s)"
    local intent_args='{
        "intent": {
            "intent_id": "'$intent_id'",
            "user": "'$MASTER_ACCOUNT'",
            "market_id": "'$TEST_MARKET_ID'",
            "intent_type": "SellShares", 
            "outcome": 1,
            "amount": "25000000",
            "max_price": null,
            "min_price": 2500,
            "deadline": '$(( $(date +%s) * 1000000000 + 3600*1000000000 ))',
            "order_type": "Market",
            "cross_chain": null
        },
        "solver_account": "solver.'$MASTER_ACCOUNT'"
    }'
    
    echo "Submitting SELL intent: $intent_id"
    echo "Intent args: $intent_args"
    
    # Submit intent via verifier
    local result=$(near call verifier.$MASTER_ACCOUNT verify_and_solve \
        "$intent_args" \
        --accountId $MASTER_ACCOUNT \
        --gas 200000000000000 2>&1)
    
    echo "Intent submission result:"
    echo "$result"
    
    rate_limit 3
    
    # Wait for solver daemon to process
    echo "Waiting for solver daemon to process intent..."
    sleep 10
    
    echo -e "${GREEN}✅ SELL intent test completed${NC}"
}

# Test 3: Check CTF token balances
test_ctf_balances() {
    echo -e "${BLUE}🪙 Test 3: CTF Token Balance Verification${NC}"
    
    # Check YES token balance for test user
    echo "Checking YES token balance for $TEST_USER_ACCOUNT..."
    local yes_balance=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
        "{\"account_id\": \"$TEST_USER_ACCOUNT\", \"token_id\": \"$TEST_MARKET_ID:1\"}" 2>/dev/null || echo "0")
    echo "YES token balance: $yes_balance"
    
    rate_limit 1
    
    # Check NO token balance for test user
    echo "Checking NO token balance for $TEST_USER_ACCOUNT..."
    local no_balance=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
        "{\"account_id\": \"$TEST_USER_ACCOUNT\", \"token_id\": \"$TEST_MARKET_ID:0\"}" 2>/dev/null || echo "0")
    echo "NO token balance: $no_balance"
    
    rate_limit 1
    
    # Check master account balances
    echo "Checking YES token balance for $MASTER_ACCOUNT..."
    local master_yes_balance=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
        "{\"account_id\": \"$MASTER_ACCOUNT\", \"token_id\": \"$TEST_MARKET_ID:1\"}" 2>/dev/null || echo "0")
    echo "Master YES token balance: $master_yes_balance"
    
    rate_limit 1
    
    echo "Checking NO token balance for $MASTER_ACCOUNT..."
    local master_no_balance=$(near view ctf.$MASTER_ACCOUNT ft_balance_of \
        "{\"account_id\": \"$MASTER_ACCOUNT\", \"token_id\": \"$TEST_MARKET_ID:0\"}" 2>/dev/null || echo "0")
    echo "Master NO token balance: $master_no_balance"
    
    rate_limit 1
    
    # Check total supply
    echo "Checking total token supply..."
    local yes_supply=$(near view ctf.$MASTER_ACCOUNT ft_total_supply \
        "{\"token_id\": \"$TEST_MARKET_ID:1\"}" 2>/dev/null || echo "0")
    local no_supply=$(near view ctf.$MASTER_ACCOUNT ft_total_supply \
        "{\"token_id\": \"$TEST_MARKET_ID:0\"}" 2>/dev/null || echo "0")
    echo "YES token total supply: $yes_supply"
    echo "NO token total supply: $no_supply"
    
    rate_limit 1
    
    echo -e "${GREEN}✅ CTF balance check completed${NC}"
}

# Test 4: Check solver order history
test_solver_orders() {
    echo -e "${BLUE}📋 Test 4: Solver Order History${NC}"
    
    # Check solver's order history
    echo "Checking solver orders..."
    local solver_orders=$(near view solver.$MASTER_ACCOUNT get_user_orders \
        "{\"user\": \"solver.$MASTER_ACCOUNT\"}" 2>/dev/null || echo "[]")
    echo "Solver orders: $solver_orders"
    
    rate_limit 1
    
    # Check solver statistics
    echo "Checking solver statistics..."
    local solver_stats=$(near view solver.$MASTER_ACCOUNT get_solver_stats \
        "{\"solver\": \"solver.$MASTER_ACCOUNT\"}" 2>/dev/null || echo "{}")
    echo "Solver stats: $solver_stats"
    
    rate_limit 1
    
    echo -e "${GREEN}✅ Solver order check completed${NC}"
}

# Test 5: Direct orderbook interaction
test_orderbook_api() {
    echo -e "${BLUE}🔧 Test 5: Orderbook API Check${NC}"
    
    if ! curl -s http://localhost:8080/health >/dev/null 2>&1; then
        echo -e "${YELLOW}⚠️  Orderbook service offline, skipping API tests${NC}"
        return
    fi
    
    # Check orderbook health
    echo "Checking orderbook health..."
    curl -s http://localhost:8080/health | jq '.' 2>/dev/null || echo "No JSON response"
    
    # Check market price if available
    echo "Checking market price..."
    curl -s "http://localhost:8080/price/$TEST_MARKET_ID/1" | jq '.' 2>/dev/null || echo "Price not available"
    
    # Check orderbook depth
    echo "Checking orderbook..."
    curl -s "http://localhost:8080/orderbook/$TEST_MARKET_ID/1" | jq '.' 2>/dev/null || echo "Orderbook not available"
    
    echo -e "${GREEN}✅ Orderbook API check completed${NC}"
}

# Monitor solver daemon logs
check_solver_logs() {
    echo -e "${BLUE}📄 Checking Solver Daemon Logs${NC}"
    
    if [ -f "logs/intent-test-solver.log" ]; then
        echo "Last 20 lines of solver daemon log:"
        tail -20 logs/intent-test-solver.log
    else
        echo -e "${YELLOW}⚠️  No solver daemon log found${NC}"
    fi
    
    if [ -f "logs/intent-test-orderbook.log" ]; then
        echo "Last 10 lines of orderbook log:"
        tail -10 logs/intent-test-orderbook.log
    fi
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
    echo "Starting End-to-End Intent Flow Testing..."
    echo ""
    
    # Setup
    get_accounts
    check_deployments
    
    # Create logs directory
    mkdir -p logs
    
    # Start services
    check_orderbook
    start_solver_daemon
    
    # Setup test environment
    create_test_market
    ensure_solver_registered
    
    echo ""
    echo -e "${PURPLE}Running Intent Flow Tests...${NC}"
    echo "========================="
    
    # Run tests
    test_buy_intent
    test_sell_intent
    test_ctf_balances
    test_solver_orders
    test_orderbook_api
    
    # Check results
    check_solver_logs
    
    echo ""
    echo -e "${GREEN}🎉 Intent Flow Testing Completed!${NC}"
    echo ""
    echo -e "${BLUE}📊 Summary:${NC}"
    echo "• Test Market: $TEST_MARKET_ID"
    echo "• Solver Account: solver.$MASTER_ACCOUNT"
    echo "• Test User: $TEST_USER_ACCOUNT"
    echo "• Master Account: $MASTER_ACCOUNT"
    echo ""
    echo -e "${BLUE}📋 Check Results:${NC}"
    echo "• Solver logs: logs/intent-test-solver.log"
    echo "• Orderbook logs: logs/intent-test-orderbook.log"
    echo "• Run 'near view verifier.$MASTER_ACCOUNT get_verified_intents \"{}\"' to see processed intents"
}

# Handle script arguments
case "${1:-main}" in
    "main"|"")
        main
        ;;
    "cleanup")
        cleanup
        ;;
    *)
        echo "Usage: $0 [main|cleanup]"
        echo "  main    - Run complete intent flow tests (default)"
        echo "  cleanup - Stop background processes"
        ;;
esac