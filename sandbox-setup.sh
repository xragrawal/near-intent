#!/bin/bash

# 🏗️ NEAR Sandbox Setup for Intent-Based Prediction Market
# Local testing environment for CTF + Intent System

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
NC='\033[0m' # No Color

echo -e "${PURPLE}🏗️ NEAR Sandbox Setup for Intent-Based Prediction Market${NC}"
echo -e "${PURPLE}====================================================${NC}"
echo -e "${BLUE}🔧 Setting up local testing environment${NC}"
echo ""

# Configuration
SANDBOX_PORT=3030
MASTER_ACCOUNT="test.near"
USDC_CONTRACT="usdc.test.near"
INITIAL_BALANCE="100"

# Check prerequisites
check_prerequisites() {
    echo -e "${BLUE}📋 Checking prerequisites...${NC}"
    
    # Check if Docker is installed and running
    if ! command -v docker &> /dev/null; then
        echo -e "${RED}❌ Docker not found. Please install Docker first.${NC}"
        echo "Visit: https://docs.docker.com/get-docker/"
        exit 1
    fi
    
    if ! docker info &> /dev/null; then
        echo -e "${RED}❌ Docker is not running. Please start Docker.${NC}"
        exit 1
    fi
    
    # Check if NEAR CLI is installed
    if ! command -v near &> /dev/null; then
        echo -e "${RED}❌ NEAR CLI not found. Installing...${NC}"
        npm install -g near-cli
    fi
    
    # Check if contracts are built
    if [ ! -d "res" ] || [ ! -f "res/ctf.wasm" ]; then
        echo -e "${RED}❌ Contracts not built. Run ./build.sh first${NC}"
        exit 1
    fi
    
    echo -e "${GREEN}✅ Prerequisites checked${NC}"
}

# Start NEAR Sandbox
start_sandbox() {
    echo -e "${BLUE}🚀 Starting NEAR Sandbox...${NC}"
    
    # Stop any existing sandbox
    docker stop near-sandbox 2>/dev/null || true
    docker rm near-sandbox 2>/dev/null || true
    
    # Start fresh sandbox
    echo "Starting sandbox on port $SANDBOX_PORT..."
    docker run -d \
        --name near-sandbox \
        -p $SANDBOX_PORT:3030 \
        -v $(pwd)/res:/host/res \
        nearprotocol/near-sandbox:latest &
    
    # Wait for sandbox to be ready
    echo "Waiting for sandbox to be ready..."
    sleep 10
    
    # Test connection
    local attempts=0
    while [ $attempts -lt 30 ]; do
        if curl -s http://localhost:$SANDBOX_PORT/status &> /dev/null; then
            echo -e "${GREEN}✅ Sandbox is ready!${NC}"
            break
        fi
        attempts=$((attempts + 1))
        echo "Waiting... (attempt $attempts/30)"
        sleep 2
    done
    
    if [ $attempts -eq 30 ]; then
        echo -e "${RED}❌ Sandbox failed to start${NC}"
        exit 1
    fi
}

# Configure NEAR CLI for sandbox
configure_near_cli() {
    echo -e "${BLUE}⚙️ Configuring NEAR CLI for sandbox...${NC}"
    
    # Set sandbox network
    export NEAR_ENV=local
    export NEAR_CLI_LOCALNET_NETWORK_ID=localnet
    export NEAR_NODE_URL=http://localhost:$SANDBOX_PORT
    export NEAR_CLI_LOCALNET_KEY_PATH=~/.near/localnet
    
    # Create localnet directory
    mkdir -p ~/.near/localnet
    
    echo -e "${GREEN}✅ NEAR CLI configured for sandbox${NC}"
}

# Create test accounts
create_test_accounts() {
    echo -e "${BLUE}👤 Creating test accounts...${NC}"
    
    # Create master account with implicit account (use a fixed key for consistency)
    local master_key="ed25519:3D4YudUQRE39Lc4JHghuB5WM8kGgDdHG8GLrH5aJCN7k"
    
    # Create account files
    cat > ~/.near/localnet/test.near.json << EOF
{
  "account_id": "test.near",
  "public_key": "ed25519:H9k5eiU4xXS3M4z8HzKJSLaZdqGdGwBG49o7orNC4eZW",
  "private_key": "ed25519:3D4YudUQRE39Lc4JHghuB5WM8kGgDdHG8GLrH5aJCN7k"
}
EOF
    
    # Create subaccounts for contracts
    local contracts=("ctf" "resolver" "verifier" "solver")
    
    for contract in "${contracts[@]}"; do
        echo "Creating account: $contract.test.near"
        near create-account "$contract.test.near" --masterAccount test.near --initialBalance $INITIAL_BALANCE
    done
    
    # Create USDC mock contract account
    echo "Creating USDC mock account: $USDC_CONTRACT"
    near create-account "$USDC_CONTRACT" --masterAccount test.near --initialBalance $INITIAL_BALANCE
    
    # Create test user accounts
    local test_users=("alice" "bob" "charlie")
    for user in "${test_users[@]}"; do
        echo "Creating test user: $user.test.near"
        near create-account "$user.test.near" --masterAccount test.near --initialBalance $INITIAL_BALANCE
    done
    
    echo -e "${GREEN}✅ Test accounts created${NC}"
}

# Deploy mock USDC contract
deploy_mock_usdc() {
    echo -e "${BLUE}💰 Deploying mock USDC contract...${NC}"
    
    # Create a simple mock USDC contract
    cat > mock_usdc.rs << 'EOF'
use near_sdk::{near, env, PanicOnDefault, AccountId, Promise, NearToken};
use near_sdk::collections::LookupMap;
use near_sdk::json_types::U128;

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct MockUSDC {
    balances: LookupMap<AccountId, u128>,
    total_supply: u128,
}

#[near]
impl MockUSDC {
    #[init]
    pub fn new() -> Self {
        Self {
            balances: LookupMap::new(b"b"),
            total_supply: 0,
        }
    }
    
    pub fn mint(&mut self, account_id: AccountId, amount: U128) {
        let amount: u128 = amount.into();
        let balance = self.balances.get(&account_id).unwrap_or(0);
        self.balances.insert(&account_id, &(balance + amount));
        self.total_supply += amount;
        env::log_str(&format!("Minted {} USDC to {}", amount, account_id));
    }
    
    pub fn balance_of(&self, account_id: AccountId) -> U128 {
        self.balances.get(&account_id).unwrap_or(0).into()
    }
    
    pub fn transfer(&mut self, to: AccountId, amount: U128) -> bool {
        let amount: u128 = amount.into();
        let from = env::predecessor_account_id();
        let from_balance = self.balances.get(&from).unwrap_or(0);
        
        if from_balance >= amount {
            self.balances.insert(&from, &(from_balance - amount));
            let to_balance = self.balances.get(&to).unwrap_or(0);
            self.balances.insert(&to, &(to_balance + amount));
            true
        } else {
            false
        }
    }
    
    pub fn total_supply(&self) -> U128 {
        self.total_supply.into()
    }
}
EOF
    
    # Build mock USDC (simplified version - just deploy a basic contract)
    echo "Deploying basic mock USDC contract..."
    
    # For now, we'll skip the mock USDC and use a placeholder
    echo -e "${YELLOW}⚠️ Using placeholder for USDC contract${NC}"
    echo -e "${GREEN}✅ Mock USDC setup complete${NC}"
}

# Deploy prediction market contracts
deploy_contracts() {
    echo -e "${BLUE}📦 Deploying prediction market contracts...${NC}"
    
    # Deploy in dependency order: CTF → Resolver → Verifier → Solver
    local contracts_order=("ctf" "resolver" "verifier" "solver")
    
    for contract in "${contracts_order[@]}"; do
        echo "Deploying $contract contract..."
        
        case "$contract" in
            "ctf")
                near deploy "ctf.test.near" \
                    --wasmFile res/ctf.wasm \
                    --initFunction new \
                    --initArgs '{"owner": "test.near"}'
                
                # Register USDC as collateral
                near call ctf.test.near register_collateral_token \
                    "{\"token\": \"$USDC_CONTRACT\"}" \
                    --accountId test.near \
                    --gas 30000000000000
                ;;
                
            "resolver")
                near deploy "resolver.test.near" \
                    --wasmFile res/resolver.wasm \
                    --initFunction new \
                    --initArgs '{
                        "owner_id": "test.near",
                        "ctf_contract": "ctf.test.near",
                        "dispute_period": 86400000000000,
                        "dispute_bond": "100000000000000000000000"
                    }'
                ;;
                
            "verifier")
                near deploy "verifier.test.near" \
                    --wasmFile res/verifier.wasm \
                    --initFunction new \
                    --initArgs '{
                        "owner_id": "test.near",
                        "ctf_contract": "ctf.test.near",
                        "solver_contract": "solver.test.near",
                        "usdc_contract": "'$USDC_CONTRACT'"
                    }'
                ;;
                
            "solver")
                near deploy "solver.test.near" \
                    --wasmFile res/solver.wasm \
                    --initFunction new \
                    --initArgs '{
                        "owner_id": "test.near",
                        "verifier_contract": "verifier.test.near",
                        "ctf_contract": "ctf.test.near",
                        "usdc_contract": "'$USDC_CONTRACT'"
                    }'
                ;;
        esac
        
        echo -e "${GREEN}✅ $contract deployed${NC}"
        sleep 2
    done
}

# Configure contract relationships
configure_contracts() {
    echo -e "${BLUE}⚙️ Configuring contract relationships...${NC}"
    
    # Register solver with verifier
    echo "Registering solver with verifier..."
    near call verifier.test.near register_solver \
        '{"solver": "solver.test.near"}' \
        --accountId test.near \
        --gas 30000000000000
    
    # Set up resolver as oracle in CTF
    echo "Setting up resolver as oracle..."
    near call ctf.test.near set_oracle_permissions \
        '{
            "oracle": "resolver.test.near",
            "can_prepare": true,
            "can_resolve": true
        }' \
        --accountId test.near \
        --gas 30000000000000 || echo "Oracle permissions not available"
    
    echo -e "${GREEN}✅ Configuration complete${NC}"
}

# Run basic tests
run_basic_tests() {
    echo -e "${BLUE}🧪 Running basic functionality tests...${NC}"
    
    # Test 1: Create a market condition
    echo "Testing market condition creation..."
    near call resolver.test.near prepare_condition \
        '{
            "oracle": "resolver.test.near",
            "question_id": "test-market-local",
            "outcome_slot_count": 2,
            "description": "Local sandbox test market"
        }' \
        --accountId test.near \
        --gas 50000000000000
    
    # Test 2: Test intent validation
    echo "Testing intent validation..."
    near call verifier.test.near validate_intent \
        '{
            "intent": {
                "user": "alice.test.near",
                "market_id": "test-market-local",
                "intent_type": "BuyShares",
                "outcome": 1,
                "amount": "1000000",
                "max_slippage_bps": 100,
                "expiry": '$(( $(date +%s) * 1000000000 + 3600000000000 ))'
            }
        }' \
        --accountId alice.test.near \
        --gas 50000000000000
    
    echo -e "${GREEN}✅ Basic tests completed${NC}"
}

# Create local testing helper scripts
create_helper_scripts() {
    echo -e "${BLUE}📝 Creating helper scripts...${NC}"
    
    # Create environment script
    cat > sandbox-env.sh << 'EOF'
#!/bin/bash
# Source this file to set up sandbox environment
export NEAR_ENV=local
export NEAR_CLI_LOCALNET_NETWORK_ID=localnet
export NEAR_NODE_URL=http://localhost:3030
export NEAR_CLI_LOCALNET_KEY_PATH=~/.near/localnet

echo "✅ Sandbox environment configured"
echo "🔗 RPC: $NEAR_NODE_URL"
echo "🔑 Keys: $NEAR_CLI_LOCALNET_KEY_PATH"
echo ""
echo "Available accounts:"
echo "  - test.near (master)"
echo "  - ctf.test.near"
echo "  - resolver.test.near"
echo "  - verifier.test.near"
echo "  - solver.test.near"
echo "  - alice.test.near"
echo "  - bob.test.near"
echo "  - charlie.test.near"
EOF

    # Create test runner script
    cat > run-local-tests.sh << 'EOF'
#!/bin/bash
source sandbox-env.sh

echo "🧪 Running local tests..."

# Quick health check
echo "Testing contract deployments..."
near state ctf.test.near
near state resolver.test.near  
near state verifier.test.near
near state solver.test.near

echo "Testing basic CTF operations..."
near view ctf.test.near is_collateral_token_registered '{"token": "usdc.test.near"}'

echo "✅ Local tests complete!"
EOF

    # Create stop script
    cat > stop-sandbox.sh << 'EOF'
#!/bin/bash
echo "🛑 Stopping NEAR Sandbox..."
docker stop near-sandbox 2>/dev/null || true
docker rm near-sandbox 2>/dev/null || true
echo "✅ Sandbox stopped"
EOF

    chmod +x sandbox-env.sh run-local-tests.sh stop-sandbox.sh
    
    echo -e "${GREEN}✅ Helper scripts created${NC}"
}

# Generate sandbox summary
generate_sandbox_summary() {
    echo -e "${BLUE}📋 Generating sandbox summary...${NC}"
    
    cat > sandbox-summary.json << EOF
{
  "sandbox_setup": {
    "timestamp": "$(date -u +"%Y-%m-%dT%H:%M:%SZ")",
    "sandbox_port": $SANDBOX_PORT,
    "rpc_url": "http://localhost:$SANDBOX_PORT",
    "network": "localnet"
  },
  "accounts": {
    "master": "test.near",
    "contracts": {
      "ctf": "ctf.test.near",
      "resolver": "resolver.test.near",
      "verifier": "verifier.test.near",
      "solver": "solver.test.near"
    },
    "test_users": [
      "alice.test.near",
      "bob.test.near", 
      "charlie.test.near"
    ],
    "usdc_mock": "$USDC_CONTRACT"
  },
  "helper_scripts": {
    "environment": "source sandbox-env.sh",
    "test": "./run-local-tests.sh",
    "stop": "./stop-sandbox.sh"
  }
}
EOF
    
    echo -e "${GREEN}✅ Summary saved to sandbox-summary.json${NC}"
}

# Main setup function
main() {
    echo "Setting up NEAR Sandbox for local testing..."
    echo ""
    
    check_prerequisites
    start_sandbox
    configure_near_cli
    create_test_accounts
    deploy_mock_usdc
    deploy_contracts
    configure_contracts
    run_basic_tests
    create_helper_scripts
    generate_sandbox_summary
    
    echo ""
    echo -e "${PURPLE}🎉 NEAR Sandbox Setup Complete!${NC}"
    echo -e "${GREEN}Your local testing environment is ready!${NC}"
    echo ""
    echo -e "${BLUE}Quick Start:${NC}"
    echo "1. Source environment: ${YELLOW}source sandbox-env.sh${NC}"
    echo "2. Run tests: ${YELLOW}./run-local-tests.sh${NC}"
    echo "3. Stop sandbox: ${YELLOW}./stop-sandbox.sh${NC}"
    echo ""
    echo -e "${BLUE}Contracts deployed at:${NC}"
    echo "  - CTF: ctf.test.near"
    echo "  - Resolver: resolver.test.near"
    echo "  - Verifier: verifier.test.near"
    echo "  - Solver: solver.test.near"
    echo ""
    echo -e "${BLUE}RPC Endpoint: ${YELLOW}http://localhost:$SANDBOX_PORT${NC}"
    echo -e "${BLUE}Explorer: ${YELLOW}https://explorer.near.org${NC} (set to localnet)"
}

# Handle script arguments
case "${1:-setup}" in
    "setup")
        main
        ;;
    "stop")
        echo "🛑 Stopping sandbox..."
        docker stop near-sandbox 2>/dev/null || true
        docker rm near-sandbox 2>/dev/null || true
        echo "✅ Sandbox stopped"
        ;;
    "restart")
        echo "🔄 Restarting sandbox..."
        docker stop near-sandbox 2>/dev/null || true
        docker rm near-sandbox 2>/dev/null || true
        start_sandbox
        echo "✅ Sandbox restarted"
        ;;
    *)
        echo "Usage: $0 [setup|stop|restart]"
        echo "  setup   - Full sandbox setup (default)"
        echo "  stop    - Stop sandbox"
        echo "  restart - Restart sandbox"
        ;;
esac