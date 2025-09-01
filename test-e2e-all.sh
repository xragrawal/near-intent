#!/bin/bash

# 🚀 Complete End-to-End Test Suite
# Runs both NEAR-native and Cross-chain intent flows

set -e

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
CYAN='\033[0;36m'
NC='\033[0m'

echo -e "${CYAN}🚀 Complete Intent-Based Prediction Market E2E Tests${NC}"
echo -e "${CYAN}====================================================${NC}"
echo -e "${BLUE}Testing both NEAR-native and Cross-chain flows${NC}"
echo ""

# Check if contracts are built
check_prerequisites() {
    echo -e "${YELLOW}📋 Checking prerequisites...${NC}"
    
    if [ ! -d "res" ]; then
        echo -e "${RED}❌ WASM files not found. Run ./build.sh first${NC}"
        exit 1
    fi
    
    local required_contracts=("ctf.wasm" "resolver.wasm" "monitor.wasm" "verifier.wasm" "solver.wasm")
    for contract in "${required_contracts[@]}"; do
        if [ ! -f "res/$contract" ]; then
            echo -e "${RED}❌ $contract not found. Run ./build.sh first${NC}"
            exit 1
        fi
    done
    
    echo -e "${GREEN}✅ All WASM files present${NC}"
}

# Run deployment if needed
ensure_deployment() {
    echo -e "${YELLOW}📦 Checking deployment status...${NC}"
    
    # Get master account
    if [ -z "$1" ]; then
        echo -e "${BLUE}🔐 Enter your NEAR testnet account ID:${NC}"
        read -p "Account ID (e.g., yourname.testnet): " MASTER_ACCOUNT
    else
        MASTER_ACCOUNT=$1
    fi
    
    # Check if contracts are deployed
    local all_deployed=true
    local contracts=("ctf" "resolver" "monitor" "verifier" "solver")
    
    for contract in "${contracts[@]}"; do
        if ! near state $contract.$MASTER_ACCOUNT &> /dev/null; then
            echo -e "${YELLOW}⚠️ Contract $contract.$MASTER_ACCOUNT not found${NC}"
            all_deployed=false
        fi
    done
    
    if [ "$all_deployed" = false ]; then
        echo -e "${YELLOW}🚀 Deploying contracts...${NC}"
        ./deploy.sh
    else
        echo -e "${GREEN}✅ All contracts already deployed${NC}"
    fi
}

# Test 1: NEAR-Native Flow
run_native_test() {
    echo ""
    echo -e "${BLUE}🧪 Test 1: NEAR-Native Intent Flow${NC}"
    echo -e "${BLUE}==================================${NC}"
    echo -e "${CYAN}Flow: NEAR User → Verifier → Solver → CTF${NC}"
    echo ""
    
    # Run native test with master account
    echo "$MASTER_ACCOUNT" | ./test-e2e-native.sh
    
    local exit_code=$?
    if [ $exit_code -eq 0 ]; then
        echo -e "${GREEN}✅ NEAR-Native test completed successfully${NC}"
    else
        echo -e "${RED}❌ NEAR-Native test failed with exit code $exit_code${NC}"
    fi
    
    return $exit_code
}

# Test 2: Cross-Chain Flow  
run_crosschain_test() {
    echo ""
    echo -e "${PURPLE}🌉 Test 2: Cross-Chain Intent Flow${NC}"
    echo -e "${PURPLE}===================================${NC}"
    echo -e "${CYAN}Flow: Ethereum User → Bridge → Monitor → Verifier → Solver → CTF${NC}"
    echo ""
    
    # Run cross-chain test with master account
    echo "$MASTER_ACCOUNT" | ./test-e2e-crosschain.sh
    
    local exit_code=$?
    if [ $exit_code -eq 0 ]; then
        echo -e "${GREEN}✅ Cross-Chain test completed successfully${NC}"
    else
        echo -e "${RED}❌ Cross-Chain test failed with exit code $exit_code${NC}"
    fi
    
    return $exit_code
}

# Generate comprehensive report
generate_report() {
    echo ""
    echo -e "${CYAN}📊 Complete Test Report${NC}"
    echo -e "${CYAN}======================${NC}"
    
    echo -e "${BLUE}Architecture Tested:${NC}"
    echo "┌─ NEAR-Native: User → Verifier → Solver → CTF Positions"  
    echo "└─ Cross-Chain: Ethereum → Bridge → Monitor → Verifier → Solver → CTF"
    echo ""
    
    echo -e "${BLUE}Contracts Tested:${NC}"
    echo "• CTF (Polymarket-style): ✅ Position creation and management"
    echo "• Resolver: ✅ Market creation and resolution" 
    echo "• Monitor: ✅ Cross-chain transaction tracking"
    echo "• Verifier: ✅ Intent validation and solver coordination"
    echo "• Solver: ✅ Intent execution and fee calculation"
    echo ""
    
    echo -e "${BLUE}Integration Points Tested:${NC}"
    echo "• Verifier → Solver cross-contract calls"
    echo "• Solver registration with Verifier"
    echo "• Bridge transaction monitoring"
    echo "• CTF integration for position management"
    echo "• USDC token handling"
    echo ""
    
    if [ $1 -eq 0 ] && [ $2 -eq 0 ]; then
        echo -e "${GREEN}🎉 All tests passed! Your Intent-Based Prediction Market is working correctly.${NC}"
        echo ""
        echo -e "${YELLOW}Next Steps:${NC}"
        echo "1. Frontend integration using Smart Wallet SDK"
        echo "2. Production deployment with mainnet contracts"
        echo "3. Monitor system with ./status.sh"
        echo "4. Scale with multiple solvers for competition"
    else
        echo -e "${RED}❌ Some tests failed. Please check the logs above.${NC}"
        echo ""
        echo -e "${YELLOW}Debugging Steps:${NC}"
        echo "1. Check individual contract states: ./status.sh"
        echo "2. Review NEAR Explorer for transaction details"
        echo "3. Check contract logs in the output above"
        echo "4. Verify account balances and permissions"
    fi
    
    echo ""
    echo -e "${CYAN}Contract Explorer Links:${NC}"
    echo "• CTF: https://explorer.testnet.near.org/accounts/ctf.$MASTER_ACCOUNT"
    echo "• Verifier: https://explorer.testnet.near.org/accounts/verifier.$MASTER_ACCOUNT" 
    echo "• Solver: https://explorer.testnet.near.org/accounts/solver.$MASTER_ACCOUNT"
    echo "• Monitor: https://explorer.testnet.near.org/accounts/monitor.$MASTER_ACCOUNT"
}

# Main execution
main() {
    local native_result=0
    local crosschain_result=0
    
    check_prerequisites
    ensure_deployment $1
    
    # Run both tests
    run_native_test || native_result=$?
    run_crosschain_test || crosschain_result=$?
    
    # Generate final report
    generate_report $native_result $crosschain_result
    
    # Exit with failure if any test failed
    if [ $native_result -ne 0 ] || [ $crosschain_result -ne 0 ]; then
        exit 1
    fi
}

main "$@"