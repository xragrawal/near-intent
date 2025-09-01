# 🚀 Cross-Chain Prediction Market Deployment Guide

Complete deployment package for NEAR testnet with workshop-aligned architecture.

## 📋 Prerequisites

1. **NEAR CLI installed**:
   ```bash
   npm install -g near-cli
   ```

2. **NEAR testnet account**:
   - Create at [wallet.testnet.near.org](https://wallet.testnet.near.org)
   - Login: `near login`

3. **Rust toolchain**:
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   rustup target add wasm32-unknown-unknown
   ```

4. **Account balance**: At least 50 NEAR for deployment costs

## 🏗️ Quick Deployment

Deploy everything with one command:

```bash
# 1. Build contracts
./build.sh

# 2. Deploy to testnet
./deploy.sh

# 3. Test deployment
./test.sh

# 4. Monitor status
./status.sh
```

## 📁 Project Structure

```
hello-near/
├── src/                          # Contract source code
│   ├── verifier.rs              # Intent verification logic
│   ├── solver.rs                # Intent execution logic
│   ├── smart_wallet.rs          # Session management
│   ├── cross_chain_monitor.rs   # Bridge monitoring
│   └── frontend/                # Frontend SDK
│       └── smart_wallet_sdk.js  # Client-side SDK
├── build.sh                     # Build script
├── deploy.sh                    # Deployment script
├── test.sh                      # Testing script
├── status.sh                    # Status monitoring
├── frontend-config.js           # Frontend configuration
└── deployment-summary.json      # Generated after deployment
```

## 🎯 Contract Architecture

### Core Contracts

1. **Verifier** (`verifier.{account}.testnet`)
   - Intent validation and verification
   - Cross-chain signature verification
   - Bridge security management
   - Market management

2. **Solver** (`solver.{account}.testnet`)
   - Intent execution logic
   - Cross-chain transaction handling
   - NEAR Bridge SDK integration
   - Monitoring integration

3. **Smart Wallet** (`smart-wallet.{account}.testnet`)
   - Session-based authentication
   - Cross-chain account linking
   - Gasless transaction support
   - Permission management

4. **Cross-Chain Monitor** (`monitor.{account}.testnet`)
   - Transaction progress tracking
   - Bridge monitoring
   - Failure recovery
   - Performance metrics

### Supporting Contracts

5. **CTF** (`ctf.{account}.testnet`)
   - Conditional Token Framework
   - Share tokenization

6. **Resolver** (`resolver.{account}.testnet`)
   - Market resolution logic
   - Oracle integration

7. **Mock USDC** (`mock-ft.{account}.testnet`)
   - Testing token for development

## 🌉 Cross-Chain Features

### Supported Chains
- **Ethereum** (Chain ID: 1) - Sepolia testnet
- **Polygon** (Chain ID: 137) - Mumbai testnet
- **Arbitrum** (Chain ID: 42161)
- **Optimism** (Chain ID: 10)
- **Base** (Chain ID: 8453)

### Bridge Integration
- **NEAR Bridge SDK** for production-ready cross-chain operations
- **OmniConnector** for multi-chain support
- **Security features**: Multi-layer verification, emergency pause, rate limiting

### Account Derivation
External addresses are mapped to NEAR accounts:
- `0x742d35cc...` → `eth742d35cc.{user}.near`

## 📊 Testing Suite

### Test Categories

1. **Basic Tests** (`./test.sh basic`)
   - Contract view functions
   - Market creation
   - Basic functionality

2. **Cross-Chain Tests** (`./test.sh crosschain`)
   - Account linking
   - Cross-chain intent verification
   - Bridge operations

3. **Security Tests** (`./test.sh security`)
   - Bridge security features
   - Emergency controls
   - Access control

4. **Monitoring Tests** (`./test.sh monitor`)
   - Progress tracking
   - Failure recovery
   - Performance monitoring

## 🔧 Configuration

### Environment Variables

```bash
export NEAR_NETWORK=testnet
export NEAR_ACCOUNT=yourname.testnet
export ETHEREUM_RPC=https://eth-sepolia.g.alchemy.com/v2/YOUR_API_KEY
export POLYGON_RPC=https://polygon-mumbai.g.alchemy.com/v2/YOUR_API_KEY
```

### Frontend Configuration

After deployment, update `frontend-config.js`:

```javascript
import nearConfig from './frontend-config.js';

// Automatically configured from deployment-summary.json
console.log('Verifier:', nearConfig.contracts.verifier);
console.log('Smart Wallet:', nearConfig.contracts.smartWallet);
```

## 📈 Monitoring & Status

### Status Checks

```bash
# Complete status check
./status.sh

# Quick health check
./status.sh health

# Contract-specific status
./status.sh contracts
./status.sh bridge
./status.sh monitor
```

### NEAR Explorer

Monitor your contracts at:
- `https://explorer.testnet.near.org/accounts/verifier.{account}.testnet`
- `https://explorer.testnet.near.org/accounts/solver.{account}.testnet`
- `https://explorer.testnet.near.org/accounts/smart-wallet.{account}.testnet`

## 🚨 Troubleshooting

### Common Issues

1. **Insufficient Balance**
   ```bash
   # Get testnet tokens
   near send yourname.testnet yourname.testnet 10
   ```

2. **Build Failures**
   ```bash
   # Clean and rebuild
   cargo clean
   ./build.sh
   ```

3. **Deployment Failures**
   ```bash
   # Check account status
   near state yourname.testnet
   
   # Verify deployment
   ./deploy.sh verify
   ```

4. **Contract Not Found**
   ```bash
   # Check if contracts are deployed
   ./status.sh contracts
   ```

### Logs and Debugging

1. **Contract Logs**: Check NEAR Explorer transaction details
2. **CLI Logs**: Use `--verbose` flag with near commands
3. **Test Logs**: Run `./test.sh` for detailed test output

## 🔒 Security Features

### Bridge Security
- Multi-layer transaction verification
- Emergency pause functionality
- Rate limiting and anomaly detection
- Automatic failure recovery

### Smart Wallet Security
- Session-based authentication
- Permission-based access control
- Cross-chain signature verification
- Secure key management

## 📚 API Reference

### Intent Structure

```rust
pub struct PredictionIntent {
    pub intent_id: String,
    pub user: AccountId,
    pub market_id: String,
    pub intent_type: IntentType,
    pub outcome: u8,
    pub amount: U128,
    pub max_price: Option<u32>,
    pub min_price: Option<u32>,
    pub deadline: U64,
    pub order_type: OrderType,
    pub cross_chain: Option<CrossChainParams>,
}
```

### Cross-Chain Parameters

```rust
pub struct CrossChainParams {
    pub source_chain_id: u64,
    pub source_user: String,
    pub source_token: String,
    pub bridge_min_amount: U128,
    pub return_to_source: bool,
}
```

## 🎛️ Advanced Configuration

### Custom Bridge Configuration

```bash
near call verifier.yourname.testnet configure_bridge \
  '{"connector_account": "custom-bridge.testnet", 
    "ethereum_rpc": "your-rpc-url", 
    "security_config": {...}}' \
  --accountId yourname.testnet
```

### Performance Tuning

```bash
# Adjust solver fees
near call solver.yourname.testnet update_fees \
  '{"solver_fee_bps": 30, "gas_fee_bps": 20}' \
  --accountId yourname.testnet
```

## 🚀 Production Deployment

For mainnet deployment:

1. Change network configuration to `mainnet`
2. Update RPC endpoints to mainnet
3. Use production bridge connectors
4. Enable additional security features
5. Set up monitoring and alerting

## 📞 Support

- **Issues**: Report at project GitHub repository
- **Documentation**: Check workshop content in `content/` directory
- **NEAR Documentation**: [docs.near.org](https://docs.near.org)
- **Bridge SDK**: [github.com/Near-One/bridge-sdk-rs](https://github.com/Near-One/bridge-sdk-rs)

## 📄 License

This project follows the workshop's open-source licensing.

---

**🎯 Ready to deploy? Run `./build.sh && ./deploy.sh` to get started!**