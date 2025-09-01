#!/bin/bash

# 🚀 Startup Script for NEAR Intent-based Prediction Marketplace
# Starts off-chain solver network and orderbook service

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
NC='\033[0m'

echo -e "${PURPLE}🎯 NEAR Intent-based Prediction Marketplace${NC}"
echo -e "${PURPLE}=========================================${NC}"
echo -e "${BLUE}Starting off-chain solver network...${NC}"
echo ""

# Configuration
MASTER_ACCOUNT="ashpk20.testnet"
ORDERBOOK_PORT=8080
LOG_DIR="./logs"

# Set FastNear RPC to avoid rate limits
export NEAR_CLI_TESTNET_RPC_SERVER_URL="https://rpc.testnet.fastnear.com"

# Create logs directory
mkdir -p $LOG_DIR

# Function to check if a port is available
check_port() {
    local port=$1
    if lsof -Pi :$port -sTCP:LISTEN -t >/dev/null ; then
        echo -e "${YELLOW}⚠️  Port $port is already in use${NC}"
        echo "Please stop the service using this port or change the configuration"
        return 1
    fi
    return 0
}

# Function to cleanup background processes on exit
cleanup() {
    echo -e "\n${YELLOW}🛑 Shutting down services...${NC}"
    
    if [ ! -z "$ORDERBOOK_PID" ]; then
        echo "Stopping orderbook service (PID: $ORDERBOOK_PID)"
        kill $ORDERBOOK_PID 2>/dev/null || true
    fi
    
    if [ ! -z "$SOLVER_PID" ]; then
        echo "Stopping solver daemon (PID: $SOLVER_PID)"
        kill $SOLVER_PID 2>/dev/null || true
    fi
    
    # Kill any remaining background processes
    jobs -p | xargs -r kill 2>/dev/null || true
    
    echo -e "${GREEN}✅ All services stopped${NC}"
    exit 0
}

# Set up signal handling
trap cleanup SIGINT SIGTERM EXIT

# Check prerequisites
echo -e "${BLUE}🔍 Checking prerequisites...${NC}"

# Check NEAR CLI
if ! command -v near &> /dev/null; then
    echo -e "${RED}❌ NEAR CLI not found. Please install with: npm install -g near-cli${NC}"
    exit 1
fi

# Check if logged in to correct account
if ! near state $MASTER_ACCOUNT &> /dev/null; then
    echo -e "${RED}❌ Not logged in as $MASTER_ACCOUNT${NC}"
    echo "Please run: near login"
    exit 1
fi

# Check Node.js for solver daemon
if ! command -v node &> /dev/null; then
    echo -e "${RED}❌ Node.js not found. Please install Node.js${NC}"
    exit 1
fi

# Check if we need to install axios for solver daemon
if ! node -e "require('axios')" 2>/dev/null; then
    echo -e "${YELLOW}📦 Installing axios for solver daemon...${NC}"
    npm install axios
fi

# Check Rust for orderbook service
if ! command -v cargo &> /dev/null; then
    echo -e "${RED}❌ Cargo not found. Please install Rust${NC}"
    exit 1
fi

# Check ports
check_port $ORDERBOOK_PORT || exit 1

echo -e "${GREEN}✅ Prerequisites verified${NC}"

# Verify contracts are deployed
echo -e "${BLUE}🔍 Verifying contract deployment...${NC}"

contracts=("verifier" "solver" "ctf" "resolver")
for contract in "${contracts[@]}"; do
    if ! near state "$contract.$MASTER_ACCOUNT" &> /dev/null; then
        echo -e "${RED}❌ Contract $contract.$MASTER_ACCOUNT not found${NC}"
        echo "Please run ./deploy.sh first"
        exit 1
    fi
done

# Check solver registration
echo "Checking solver registration..."
solver_output=$(near view verifier.$MASTER_ACCOUNT is_solver_registered '{"solver": "solver.'$MASTER_ACCOUNT'"}' 2>/dev/null || echo "false")
solver_registered=$(echo "$solver_output" | grep -E "^(true|false)$" | head -n 1 || echo "false")

if [ "$solver_registered" != "true" ]; then
    echo -e "${RED}❌ Solver not registered with verifier${NC}"
    echo "Please register the solver first:"
    echo "near call verifier.$MASTER_ACCOUNT register_solver '{\"solver\": \"solver.$MASTER_ACCOUNT\"}' --accountId $MASTER_ACCOUNT --gas 30000000000000"
    exit 1
fi

echo -e "${GREEN}✅ All contracts deployed and configured${NC}"

# Build orderbook service
echo -e "${BLUE}🔨 Building orderbook service...${NC}"
cd orderbook-service

if ! cargo build --release; then
    echo -e "${RED}❌ Failed to build orderbook service${NC}"
    exit 1
fi

echo -e "${GREEN}✅ Orderbook service built successfully${NC}"

# Start orderbook service
echo -e "${BLUE}🚀 Starting orderbook service on port $ORDERBOOK_PORT...${NC}"

# Set environment variables for the orderbook service
export RUST_LOG=info
export DATABASE_URL="postgresql://postgres.fyusqrltfqpffxbfnbhs:Qnzxc91227@aws-1-ap-southeast-1.pooler.supabase.com:6543/postgres"
export NEAR_NETWORK="testnet"
export VERIFIER_CONTRACT="verifier.$MASTER_ACCOUNT"
export CTF_CONTRACT="ctf.$MASTER_ACCOUNT"

# Start orderbook in background
cargo run --release > ../logs/orderbook.log 2>&1 &
ORDERBOOK_PID=$!

cd ..

# Wait for orderbook to start
echo "Waiting for orderbook service to start..."
sleep 5

# Check if orderbook is running
if ! kill -0 $ORDERBOOK_PID 2>/dev/null; then
    echo -e "${RED}❌ Orderbook service failed to start${NC}"
    echo "Check logs/orderbook.log for details"
    exit 1
fi

# Test orderbook health
if curl -s http://localhost:$ORDERBOOK_PORT/health >/dev/null; then
    echo -e "${GREEN}✅ Orderbook service is healthy${NC}"
else
    echo -e "${YELLOW}⚠️  Orderbook service may still be starting...${NC}"
fi

# Start solver daemon
echo -e "${BLUE}🤖 Starting solver daemon...${NC}"

# Make solver daemon executable
chmod +x solver-daemon.js

# Start solver daemon in background
./solver-daemon.js > logs/solver.log 2>&1 &
SOLVER_PID=$!

# Wait for solver daemon to initialize
sleep 3

# Check if solver daemon is running
if ! kill -0 $SOLVER_PID 2>/dev/null; then
    echo -e "${RED}❌ Solver daemon failed to start${NC}"
    echo "Check logs/solver.log for details"
    exit 1
fi

echo -e "${GREEN}✅ Solver daemon started successfully${NC}"

# Display service status
echo ""
echo -e "${PURPLE}📊 Service Status${NC}"
echo "================="
echo -e "${GREEN}✅ Orderbook Service:${NC} http://localhost:$ORDERBOOK_PORT (PID: $ORDERBOOK_PID)"
echo -e "${GREEN}✅ Solver Daemon:${NC} Monitoring intents (PID: $SOLVER_PID)"
echo ""

# Display useful endpoints
echo -e "${BLUE}🔗 Available Endpoints:${NC}"
echo "• Health Check: http://localhost:$ORDERBOOK_PORT/health"
echo "• Market Price: http://localhost:$ORDERBOOK_PORT/price/{market_id}/{outcome}"
echo "• Orderbook: http://localhost:$ORDERBOOK_PORT/orderbook/{market_id}/{outcome}"
echo "• Solver API: http://localhost:$ORDERBOOK_PORT/solver/*"
echo ""

# Display log locations
echo -e "${BLUE}📋 Log Files:${NC}"
echo "• Orderbook: logs/orderbook.log"
echo "• Solver: logs/solver.log"
echo ""

echo -e "${GREEN}🎉 All services are running!${NC}"
echo ""
echo -e "${YELLOW}💡 Tips:${NC}"
echo "• Press Ctrl+C to stop all services"
echo "• Monitor logs with: tail -f logs/orderbook.log"
echo "• Test with: ./test.sh"
echo ""
echo -e "${BLUE}⏳ Services are now ready to process intents...${NC}"

# Keep the script running and monitor services
while true; do
    # Check if services are still running
    if ! kill -0 $ORDERBOOK_PID 2>/dev/null; then
        echo -e "${RED}❌ Orderbook service stopped unexpectedly${NC}"
        break
    fi
    
    if ! kill -0 $SOLVER_PID 2>/dev/null; then
        echo -e "${RED}❌ Solver daemon stopped unexpectedly${NC}"
        break
    fi
    
    sleep 10
done

# If we get here, one of the services failed
echo -e "${RED}⚠️  Service failure detected. Check log files for details.${NC}"
exit 1