#!/bin/bash

# 📊 Real-time Intent Flow Monitor
# Watches intent processing in real-time

# Colors
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
PURPLE='\033[0;35m'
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

echo -e "${PURPLE}📊 Intent Flow Monitor for $MASTER_ACCOUNT${NC}"
echo -e "${PURPLE}===========================================${NC}"

monitor_intents() {
    while true; do
        clear
        echo -e "${PURPLE}📊 Intent Flow Monitor - $(date)${NC}"
        echo "=========================================="
        
        # Get verified intents count
        local intent_count=$(near view verifier.$MASTER_ACCOUNT get_verified_intents_count '{}' 2>/dev/null || echo "0")
        echo -e "${BLUE}📝 Verified Intents Count: $intent_count${NC}"
        
        # Get recent verified intents
        echo -e "${BLUE}🎯 Recent Verified Intents:${NC}"
        local intents=$(near view verifier.$MASTER_ACCOUNT get_verified_intents '{}' 2>/dev/null)
        if [ "$intents" != "[]" ] && [ ! -z "$intents" ]; then
            echo "$intents" | jq -r '.[] | "• ID: \(.intent_id) | User: \(.user) | Type: \(.intent_type) | Amount: \(.amount)"' 2>/dev/null || echo "$intents"
        else
            echo "  No verified intents found"
        fi
        
        echo ""
        
        # Check solver registration
        local solver_registered=$(near view verifier.$MASTER_ACCOUNT is_solver_registered "{\"solver\": \"solver.$MASTER_ACCOUNT\"}" 2>/dev/null | grep -E "^(true|false)$" | head -1)
        if [ "$solver_registered" = "true" ]; then
            echo -e "${GREEN}✅ Solver registered${NC}"
        else
            echo -e "${YELLOW}⚠️  Solver not registered${NC}"
        fi
        
        # Check orderbook status
        if curl -s http://localhost:8080/health >/dev/null 2>&1; then
            echo -e "${GREEN}✅ Orderbook service online${NC}"
        else
            echo -e "${YELLOW}⚠️  Orderbook service offline${NC}"
        fi
        
        # Check solver daemon logs
        if [ -f "logs/solver.log" ]; then
            echo -e "${BLUE}📄 Recent Solver Activity:${NC}"
            tail -5 logs/solver.log | grep -E "(New intent detected|Intent processed|Error)" || echo "  No recent activity"
        elif [ -f "logs/intent-test-solver.log" ]; then
            echo -e "${BLUE}📄 Recent Solver Activity:${NC}"
            tail -5 logs/intent-test-solver.log | grep -E "(New intent detected|Intent processed|Error)" || echo "  No recent activity"
        fi
        
        echo ""
        echo -e "${YELLOW}Press Ctrl+C to stop monitoring${NC}"
        
        sleep 5
    done
}

# Handle script arguments
case "${1:-monitor}" in
    "monitor"|"")
        monitor_intents
        ;;
    "snapshot")
        echo -e "${PURPLE}📊 Intent Flow Snapshot${NC}"
        echo "======================="
        
        echo "Verified Intents:"
        near view verifier.$MASTER_ACCOUNT get_verified_intents '{}'
        
        echo ""
        echo "Solver Registration:"
        near view verifier.$MASTER_ACCOUNT is_solver_registered "{\"solver\": \"solver.$MASTER_ACCOUNT\"}"
        
        echo ""
        echo "Platform Config:"
        near view verifier.$MASTER_ACCOUNT get_platform_config '{}'
        ;;
    *)
        echo "Usage: $0 [monitor|snapshot]"
        echo "  monitor   - Real-time monitoring (default)"
        echo "  snapshot  - One-time status snapshot"
        ;;
esac