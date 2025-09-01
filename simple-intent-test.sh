#!/bin/bash

# 🎯 Simple Intent Flow Test
# Tests the basic intent submission and solver discovery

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

echo -e "${PURPLE}🎯 Simple Intent Flow Test${NC}"
echo -e "${PURPLE}=========================${NC}"
echo "Using account: $MASTER_ACCOUNT"
echo ""

# Test 1: Check existing verified intents
echo -e "${BLUE}📋 Step 1: Checking Existing Verified Intents${NC}"
VERIFIED_INTENTS=$(near view verifier.$MASTER_ACCOUNT get_verified_intents '{}')
echo "Current verified intents:"
echo "$VERIFIED_INTENTS"

if echo "$VERIFIED_INTENTS" | grep -q "test_intent_1756064749"; then
    echo -e "${GREEN}✅ Found existing intent that solver can process${NC}"
    EXISTING_INTENT_ID="test_intent_1756064749"
else
    echo -e "${YELLOW}⚠️  No existing intents found${NC}"
fi

echo ""

# Test 2: Start solver daemon temporarily to test discovery
echo -e "${BLUE}🤖 Step 2: Testing Solver Intent Discovery${NC}"

# Create logs directory
mkdir -p logs

# Kill any existing solver daemon
pkill -f "solver-daemon.js" 2>/dev/null || true

echo "Starting solver daemon for 15 seconds to test intent discovery..."
timeout 15s ./solver-daemon.js > logs/simple-test-solver.log 2>&1 &
SOLVER_PID=$!

sleep 3

# Check if solver discovered intents
echo "Checking solver daemon logs..."
if [ -f "logs/simple-test-solver.log" ]; then
    echo "Solver daemon output:"
    cat logs/simple-test-solver.log
else
    echo -e "${RED}❌ No solver log found${NC}"
fi

echo ""

# Test 3: Submit a simple intent using existing market
echo -e "${BLUE}🎯 Step 3: Submitting Simple Intent${NC}"

# Use an existing market ID from verified intents
if [ ! -z "$EXISTING_INTENT_ID" ]; then
    EXISTING_MARKET=$(echo "$VERIFIED_INTENTS" | jq -r '.[] | select(.intent_id == "'$EXISTING_INTENT_ID'") | .market_id' 2>/dev/null)
    echo "Using existing market: $EXISTING_MARKET"
    
    # Create a new simple intent for the same market
    SIMPLE_INTENT_ID="simple_test_$(date +%s)"
    
    echo "Submitting simple intent: $SIMPLE_INTENT_ID"
    
    # Submit via CLI (same method we proved working earlier)
    near call verifier.$MASTER_ACCOUNT verify_and_solve '{
        "intent": {
            "intent_id": "'$SIMPLE_INTENT_ID'",
            "user": "'$MASTER_ACCOUNT'",
            "market_id": "'$EXISTING_MARKET'",
            "intent_type": "BuyShares",
            "outcome": 1,
            "amount": "5000000",
            "deadline": '$(( $(date +%s) * 1000000000 + 3600*1000000000 ))',
            "order_type": "Market",
            "cross_chain": null
        },
        "solver_account": "solver.'$MASTER_ACCOUNT'"
    }' --accountId $MASTER_ACCOUNT --gas 200000000000000
    
    sleep 3
    
    # Check if intent was added
    echo ""
    echo "Checking updated verified intents..."
    NEW_INTENTS=$(near view verifier.$MASTER_ACCOUNT get_verified_intents '{}')
    echo "$NEW_INTENTS"
    
    if echo "$NEW_INTENTS" | grep -q "$SIMPLE_INTENT_ID"; then
        echo -e "${GREEN}✅ Intent successfully added to verified list${NC}"
    else
        echo -e "${YELLOW}⚠️  Intent not found in verified list${NC}"
    fi
    
else
    echo -e "${YELLOW}⚠️  No existing market found, skipping intent submission${NC}"
fi

echo ""

# Test 4: Check orderbook interaction
echo -e "${BLUE}🔧 Step 4: Testing Orderbook Integration${NC}"

if curl -s http://localhost:8080/health >/dev/null 2>&1; then
    echo -e "${GREEN}✅ Orderbook service is online${NC}"
    
    # Test health endpoint
    echo "Orderbook health:"
    curl -s http://localhost:8080/health | jq '.' 2>/dev/null || echo "Health check successful"
    
else
    echo -e "${YELLOW}⚠️  Orderbook service is offline${NC}"
    echo "The solver daemon will show 'orderbook offline' messages, which is expected"
fi

echo ""

# Test 5: Monitor solver for a bit longer
echo -e "${BLUE}⏱️  Step 5: Extended Solver Monitoring (30 seconds)${NC}"

# Kill existing solver and start fresh
pkill -f "solver-daemon.js" 2>/dev/null || true
sleep 2

echo "Starting extended solver monitoring..."
timeout 30s ./solver-daemon.js 2>&1 | while read line; do
    echo "[$(date '+%H:%M:%S')] $line"
done

echo ""
echo -e "${GREEN}🎉 Simple Intent Flow Test Complete!${NC}"
echo ""
echo -e "${BLUE}📊 Summary:${NC}"
echo "• Account: $MASTER_ACCOUNT"
echo "• Solver: solver.$MASTER_ACCOUNT"
echo "• Verifier: verifier.$MASTER_ACCOUNT"
echo ""
echo -e "${BLUE}📋 Key Findings:${NC}"
if [ -f "logs/simple-test-solver.log" ]; then
    echo "• Solver daemon logs: logs/simple-test-solver.log"
    
    # Analyze logs
    if grep -q "Successfully parsed" logs/simple-test-solver.log; then
        echo -e "${GREEN}• ✅ Solver successfully parsed intents from contract${NC}"
    fi
    
    if grep -q "New intent detected" logs/simple-test-solver.log; then
        echo -e "${GREEN}• ✅ Solver detected new intents${NC}"
    fi
    
    if grep -q "orderbook offline" logs/simple-test-solver.log; then
        echo -e "${YELLOW}• ⚠️  Orderbook service was offline during test${NC}"
    fi
    
    if grep -q "Intent processed" logs/simple-test-solver.log; then
        echo -e "${GREEN}• ✅ Solver successfully processed intents${NC}"
    fi
fi

echo ""
echo -e "${BLUE}🔧 Next Steps:${NC}"
echo "1. Ensure orderbook service is running: cd orderbook-service && cargo run"
echo "2. Monitor real-time: ./monitor-intents.sh" 
echo "3. Submit more intents manually using the working CLI method"

# Cleanup
pkill -f "solver-daemon.js" 2>/dev/null || true