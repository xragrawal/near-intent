# Prediction Marketplace Testing Guide

This document describes the comprehensive testing suite for the NEAR Intent-based Prediction Marketplace, following the NEAR Intent workshop testing patterns.

## 🧪 Test Types Overview

Our testing suite includes all levels recommended by the NEAR Intent workshop:

### 1. **Unit Tests** (Rust)
- Individual contract method testing
- Mock blockchain environment using `VMContextBuilder`
- Fast execution, no network calls
- **Location**: `src/*/tests.rs` modules within each contract

### 2. **Integration Tests** (Rust)
- Cross-contract interaction testing
- Uses `near-workspaces` for realistic blockchain simulation
- Tests callback patterns and promise handling
- **Location**: `tests/test_integration.rs`

### 3. **End-to-End Tests** (Rust)
- Complete prediction marketplace workflows
- Full intent lifecycle testing
- Error handling scenarios
- **Location**: `tests/test_e2e.rs`

### 4. **Solver Competition Tests** (Rust)
- Multiple solver registration and performance
- Competitive execution testing
- Failure handling validation
- **Location**: `tests/test_solver_competition.rs`

### 5. **Performance Tests** (Rust)
- Gas consumption benchmarks
- Load testing with concurrent intents
- Memory efficiency validation
- **Location**: `tests/test_performance.rs`

### 6. **JavaScript Integration Tests**
- Real blockchain interaction using `near-api-js`
- Frontend integration simulation
- Testnet deployment validation
- **Location**: `tests/integration-tests.js`

## 🚀 Running Tests

### Prerequisites

1. **Rust and Cargo**: Install from [rustup.rs](https://rustup.rs/)
2. **NEAR CLI**: `npm install -g near-cli`
3. **Node.js**: For JavaScript integration tests
4. **WASM target**: `rustup target add wasm32-unknown-unknown`

### Quick Test Commands

```bash
# Run all unit tests
npm run test:unit

# Run integration tests  
npm run test:integration-rust

# Run end-to-end tests
npm run test:e2e

# Run performance tests
npm run test:performance

# Run solver competition tests  
npm run test:competition

# Run ALL Rust tests
npm run test:all

# JavaScript integration tests (requires testnet setup)
npm run test:js
```

### Individual Test Categories

```bash
# Unit tests only
cargo test --lib

# Specific integration test
cargo test --test test_integration

# Specific end-to-end test 
cargo test --test test_e2e -- test_full_prediction_lifecycle

# Performance benchmarks
cargo test --test test_performance -- test_gas_consumption_benchmarks

# Solver competition
cargo test --test test_solver_competition -- test_multiple_solver_registration
```

## 📊 Test Coverage

### Contract Coverage

| Contract | Unit Tests | Integration Tests | E2E Tests |
|----------|------------|-------------------|-----------|
| **ConditionalTokenFramework** | ✅ | ✅ | ✅ |
| **PredictionVerifier** | ✅ | ✅ | ✅ |
| **PredictionSolver** | ✅ | ✅ | ✅ |
| **MarketResolver** | ✅ | ✅ | ✅ |

### Feature Coverage

| Feature | Test Type | Status |
|---------|-----------|--------|
| Intent Verification | Unit + Integration | ✅ |
| Solver Execution | Unit + Integration + E2E | ✅ |
| Callback Patterns | Integration + E2E | ✅ |
| Market Creation | Unit + E2E | ✅ |
| Token Minting/Redemption | E2E | ✅ |
| Market Resolution | E2E | ✅ |
| Solver Competition | Competition Tests | ✅ |
| Gas Efficiency | Performance Tests | ✅ |
| Error Handling | E2E + Integration | ✅ |

## 🔍 Key Test Scenarios

### Intent Flow Testing
- ✅ BuyShares intent verification and execution
- ✅ SellShares intent processing  
- ✅ MintComplete token splitting
- ✅ RedeemWinning position redemption
- ✅ Callback result handling

### Market Lifecycle Testing
- ✅ Market creation and validation
- ✅ Multiple user participation
- ✅ Oracle resolution submission
- ✅ Dispute mechanism testing
- ✅ Final payout distribution

### Performance Testing
- ✅ Gas consumption benchmarks
- ✅ Concurrent intent processing
- ✅ Memory efficiency under load
- ✅ Query performance with many records

### Error Scenarios
- ✅ Unregistered solver rejection
- ✅ Invalid amount validation
- ✅ Duplicate intent handling
- ✅ Failed solver execution handling

## 📈 Performance Benchmarks

Based on our performance tests:

| Operation | Average Gas | Max Acceptable |
|-----------|-------------|----------------|
| Intent Verification | ~5-15 TGas | 50 TGas |
| Market Creation | ~10-20 TGas | 100 TGas |
| Token Minting | ~8-12 TGas | 30 TGas |
| Position Redemption | ~6-10 TGas | 25 TGas |

## 🧰 Testing Tools Used

- **near-workspaces**: Rust integration testing framework
- **VMContextBuilder**: Mock blockchain environment for unit tests
- **near-api-js**: JavaScript blockchain interaction
- **tokio**: Async runtime for Rust tests
- **serde_json**: JSON handling in tests

## 💡 Best Practices

### Writing Tests

1. **Use descriptive test names** that explain the scenario
2. **Follow AAA pattern**: Arrange, Act, Assert
3. **Test both success and failure paths**
4. **Use realistic test data** matching production usage
5. **Verify gas consumption** stays within limits

### Test Data

```rust
// Good: Realistic test data
let intent = PredictionIntent {
    intent_id: "user-btc-prediction-001".to_string(),
    user: "alice.testnet".parse().unwrap(),
    market_id: "btc-100k-2025".to_string(),
    intent_type: IntentType::BuyShares,
    outcome: 1, // YES
    amount: U128(10_000_000), // 10 USDC
    max_price: Some(7500), // $0.75
    deadline: future_timestamp,
    order_type: OrderType::Limit,
};
```

### Performance Testing

```rust
// Measure gas consumption
let result = contract.call("verify_and_solve")
    .args_json(json!(intent))
    .transact()
    .await?;

assert!(result.total_gas_burnt < MAX_ACCEPTABLE_GAS);
```

## 🔧 Troubleshooting

### Common Issues

1. **Test timeouts**: Increase gas allocation for complex operations
2. **Promise failures**: Check callback implementations
3. **Account setup**: Ensure test accounts have sufficient balance
4. **WASM compilation**: Run `cargo near build` before integration tests

### Debug Tips

```bash
# Run with logs
RUST_LOG=debug cargo test

# Run single test with output
cargo test test_name -- --nocapture

# Show gas usage
NEAR_NO_LOGS=0 cargo test --test test_performance
```

## 📝 Adding New Tests

### Unit Test Template

```rust
#[test]
fn test_new_feature() {
    testing_env!(get_context("alice.testnet"));
    
    let mut contract = PredictionVerifier::new(/* params */);
    
    // Arrange
    let input = create_test_input();
    
    // Act
    let result = contract.new_method(input);
    
    // Assert
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), expected_value);
}
```

### Integration Test Template

```rust
#[tokio::test]
async fn test_new_integration() -> Result<(), Box<dyn std::error::Error>> {
    let worker = near_workspaces::sandbox().await?;
    let wasm = near_workspaces::compile_project("./").await?;
    
    let contract = worker.dev_deploy(&wasm).await?;
    let user = worker.dev_create_account().await?;
    
    // Test logic here
    
    Ok(())
}
```

## 🎯 Next Steps

To extend the testing suite:

1. **Add property-based tests** using `quickcheck`
2. **Implement fuzzing tests** for edge case discovery
3. **Add chaos testing** for network failure scenarios
4. **Create load testing** for production readiness
5. **Add security tests** for potential vulnerabilities

---

**Remember**: Testing is critical for intent-based systems due to financial risks and complex cross-contract interactions. Our comprehensive test suite ensures the prediction marketplace is robust, efficient, and ready for production use! 🚀