#!/bin/bash

# 🧪 Testing Script for Intent-Based Prediction Market
# Comprehensive CTF + Intent System Testing
# Tests: CTF operations, Intent validation, Cross-chain bridge, Market resolution

set -e  # Exit on any error

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
NC='\033[0m' # No Color

# Configuration
NETWORK="testnet"
MASTER_ACCOUNT=""
GAS_LIMIT="30000000000000"
USDC_CONTRACT="3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af"

# Test tracking
TESTS_PASSED=0
TESTS_FAILED=0

echo -e "${PURPLE}🧪 Intent-Based Prediction Market Testing${NC}"
echo -e "${PURPLE}=========================================${NC}"
echo -e "${BLUE}🔬 Comprehensive CTF + Intent System Tests${NC}"
echo ""

# Get master account
get_master_account() {
    if [ -f "deployment-summary.json" ]; then
        MASTER_ACCOUNT=$(cat deployment-summary.json | grep '"masterAccount"' | cut -d'"' -f4)
        echo -e "${GREEN}✅ Found deployment: $MASTER_ACCOUNT${NC}"
    else
        echo -e "${BLUE}🔐 Enter your NEAR testnet account ID:${NC}"
        read -p "Account ID (e.g., yourname.testnet): " MASTER_ACCOUNT
        
        if [[ ! "$MASTER_ACCOUNT" == *.testnet ]]; then
            echo -e "${RED}❌ Please use a .testnet account${NC}"
            exit 1
        fi
    fi
    
    echo -e "${GREEN}✅ Using master account: $MASTER_ACCOUNT${NC}"
}

# Test result tracking
run_test() {
    local test_name="$1"
    local test_command="$2"
    
    echo -e "${BLUE}🧪 Testing: $test_name${NC}"
    
    if eval "$test_command"; then
        echo -e "${GREEN}   ✅ PASSED: $test_name${NC}"
        TESTS_PASSED=$((TESTS_PASSED + 1))
    else
        echo -e "${RED}   ❌ FAILED: $test_name${NC}"
        TESTS_FAILED=$((TESTS_FAILED + 1))
    fi
    echo ""
}

# Test 1: Contract deployment verification
test_deployments() {
    echo -e "${YELLOW}[TEST SUITE 1] Contract Deployments${NC}"
    
    local contracts=("ctf" "resolver" "verifier" "solver")
    
    for contract in "${contracts[@]}"; do
        run_test "Contract deployment: $contract" "near state $contract.$MASTER_ACCOUNT &> /dev/null"
    done
}

# Test 2: CTF Core Operations
test_ctf_operations() {
    echo -e "${YELLOW}[TEST SUITE 2] CTF Core Operations${NC}"
    
    # Test collateral token registration
    run_test "USDC collateral registration" "near view ctf.$MASTER_ACCOUNT is_collateral_token_registered '{\"token\": \"$USDC_CONTRACT\"}'"
    
    # Test condition preparation
    local question_id="test-ctf-$(date +%s)"
    run_test "Prepare market condition" "near call ctf.$MASTER_ACCOUNT prepare_condition '{
        \"oracle\": \"resolver.$MASTER_ACCOUNT\",
        \"question_id\": \"$question_id\",
        \"outcome_slot_count\": 2
    }' --accountId $MASTER_ACCOUNT --gas $GAS_LIMIT"
    
    # Test condition retrieval
    local condition_id=\$(echo -n "resolver.$MASTER_ACCOUNT$question_id" | sha256sum | cut -d' ' -f1)
    run_test "Retrieve condition data" "near view ctf.$MASTER_ACCOUNT get_condition '{\"condition_id\": \"$condition_id\"}'"
    
    # Test collection ID generation
    run_test "Generate collection ID" "near view ctf.$MASTER_ACCOUNT get_collection_id '{
        \"condition_id\": \"$condition_id\",
        \"index_set\": [\"1\"]
    }'"
}

# Test 3: Market Resolution Flow
test_resolution_flow() {
    echo -e "${YELLOW}[TEST SUITE 3] Market Resolution${NC}"
    
    local question_id="test-resolution-$(date +%s)"
    
    # Prepare condition
    run_test "Prepare resolution test condition" "near call resolver.$MASTER_ACCOUNT prepare_condition '{
        \"oracle\": \"resolver.$MASTER_ACCOUNT\",
        \"question_id\": \"$question_id\",
        \"outcome_slot_count\": 2,
        \"description\": \"Test market for resolution\"
    }' --accountId $MASTER_ACCOUNT --gas $GAS_LIMIT"
    
    # Test resolution
    run_test "Resolve market condition" "near call resolver.$MASTER_ACCOUNT resolve_condition '{
        \"question_id\": \"$question_id\",
        \"payouts\": [\"1000000000000000000\", \"0\"]
    }' --accountId $MASTER_ACCOUNT --gas $GAS_LIMIT"
}

# Test 4: Intent Validation
test_intent_validation() {
    echo -e "${YELLOW}[TEST SUITE 4] Intent Validation${NC}"
    
    local market_id="test-intent-$(date +%s)"
    local future_timestamp=\$(($(date +%s) * 1000000000 + 3600000000000))
    
    # Valid intent test
    run_test "Validate valid intent" "near call verifier.$MASTER_ACCOUNT validate_intent '{
        \"intent\": {
            \"user\": \"$MASTER_ACCOUNT\",
            \"market_id\": \"$market_id\",
            \"intent_type\": \"BuyShares\",
            \"outcome\": 1,
            \"amount\": \"1000000\",
            \"max_slippage_bps\": 100,
            \"expiry\": $future_timestamp
        }
    }' --accountId $MASTER_ACCOUNT --gas $GAS_LIMIT"
    
    # Test solver registration status
    run_test "Check solver registration" "near view verifier.$MASTER_ACCOUNT is_solver_registered '{\"solver\": \"solver.$MASTER_ACCOUNT\"}'"
}

# Test 5: Solver Execution Logic
test_solver_execution() {
    echo -e "${YELLOW}[TEST SUITE 5] Solver Execution${NC}"
    
    local market_id="test-execution-$(date +%s)"
    
    # Test execution simulation
    run_test "Simulate intent execution" "near call solver.$MASTER_ACCOUNT execute_intent '{
        \"intent\": {
            \"user\": \"$MASTER_ACCOUNT\",
            \"market_id\": \"$market_id\",
            \"intent_type\": \"BuyShares\",
            \"outcome\": 1,
            \"amount\": \"1000000\",
            \"max_slippage_bps\": 100,
            \"expiry\": \$(($(date +%s) * 1000000000 + 3600000000000))
        },
        \"additional_data\": null
    }' --accountId $MASTER_ACCOUNT --gas $GAS_LIMIT"
}

# Generate test report
generate_test_report() {
    local report_file="test-report.json"
    local total_tests=$((TESTS_PASSED + TESTS_FAILED))
    local success_rate=0
    
    if [ $total_tests -gt 0 ]; then
        success_rate=$((TESTS_PASSED * 100 / total_tests))
    fi
    
    echo -e "${BLUE}📊 Generating test report...${NC}"
    
    cat > $report_file << EOF
{
  "test_run": {
    "timestamp": "$(date -u +"%Y-%m-%dT%H:%M:%SZ")",
    "network": "$NETWORK",
    "master_account": "$MASTER_ACCOUNT",
    "total_tests": $total_tests,
    "tests_passed": $TESTS_PASSED,
    "tests_failed": $TESTS_FAILED,
    "success_rate_percent": $success_rate
  },
  "contracts_tested": {
    "ctf": "ctf.$MASTER_ACCOUNT",
    "resolver": "resolver.$MASTER_ACCOUNT",
    "verifier": "verifier.$MASTER_ACCOUNT",
    "solver": "solver.$MASTER_ACCOUNT"
  },
  "status": "$([ $TESTS_FAILED -eq 0 ] && echo "all_passed" || echo "some_failed")"
}
EOF
    
    echo -e "${GREEN}✅ Test report saved: $report_file${NC}"
}

# Main testing function
main() {
    echo "Starting comprehensive test suite..."
    echo ""
    
    get_master_account
    
    # Run all test suites
    test_deployments
    test_ctf_operations
    test_resolution_flow
    test_intent_validation
    test_solver_execution
    
    # Generate results
    generate_test_report
    
    echo ""
    echo -e "${PURPLE}🧪 Testing Complete!${NC}"
    echo -e "${BLUE}Test Results Summary:${NC}"
    echo "===================="
    echo -e "${GREEN}✅ Tests Passed: $TESTS_PASSED${NC}"
    if [ $TESTS_FAILED -gt 0 ]; then
        echo -e "${RED}❌ Tests Failed: $TESTS_FAILED${NC}"
    else
        echo -e "${GREEN}🎉 All tests passed!${NC}"
    fi
    echo ""
    
    local total_tests=$((TESTS_PASSED + TESTS_FAILED))
    if [ $total_tests -gt 0 ]; then
        local success_rate=$((TESTS_PASSED * 100 / total_tests))
        echo -e "${BLUE}Success Rate: $success_rate%${NC}"
    fi
    echo ""
    
    if [ $TESTS_FAILED -eq 0 ]; then
        echo -e "${GREEN}✅ Your Intent-Based Prediction Market is working correctly!${NC}"
        echo -e "${BLUE}Ready for production use on NEAR testnet${NC}"
    else
        echo -e "${YELLOW}⚠️ Some tests failed. Please review the issues above.${NC}"
        echo -e "${BLUE}Check test-report.json for detailed results${NC}"
    fi
    
    echo ""
    echo -e "${BLUE}📋 View detailed report: cat test-report.json${NC}"
}

# Handle script arguments
case "${1:-test}" in
    "test")
        main
        ;;
    "quick")
        echo -e "${YELLOW}Running quick test suite...${NC}"
        get_master_account
        test_deployments
        test_ctf_operations
        echo -e "${GREEN}✅ Quick tests complete${NC}"
        ;;
    *)
        echo "Usage: $0 [test|quick]"
        echo "  test  - Full test suite (default)"
        echo "  quick - Basic deployment and CTF tests"
        ;;
esac