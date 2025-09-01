# USDC Cross-Chain Integration

This document outlines the official Circle USDC contract addresses used across all supported networks in the Cross-Chain Prediction Marketplace.

## Official USDC Contract Addresses

All USDC contract addresses are sourced from the official Circle documentation: [https://developers.circle.com/stablecoins/usdc-contract-addresses](https://developers.circle.com/stablecoins/usdc-contract-addresses)

### NEAR Protocol
- **Testnet**: `3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af`
- **Mainnet**: `17208628f84f5d6ad33f0da3bbbeb27ffcb398eac501a31bd6ad2011e36133a1`

### Ethereum
- **Sepolia Testnet**: `0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238`
- **Mainnet**: `0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48`

### Polygon
- **Amoy Testnet**: `0x41E94Eb019C0762f9Bfcf9Fb1E58725BfB0e7582`
- **Mainnet**: `0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359`

### Arbitrum
- **Sepolia Testnet**: `0x75faf114eafb1BDbe2F0316DF893fd58CE46AA4d`
- **Mainnet**: `0xaf88d065e77c8cC2239327C5EDb3A432268e5831`

### Base
- **Sepolia Testnet**: `0x036CbD53842c5426634e7929541eC2318f3dCF7e`
- **Mainnet**: `0x833589fCD6eDb6eDb6E08f4c7C32D4f71b54bdA02913`

### Optimism
- **Sepolia Testnet**: `0x5fd84259d66Cd46123540766Be93DFE6D43130D7`
- **Mainnet**: `0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85`

## Getting Test USDC

### For Testnet Development

1. **NEAR Testnet USDC**: Available through Circle's testnet faucet
2. **Ethereum Sepolia USDC**: Use Circle's testnet faucet at [https://faucet.circle.com/](https://faucet.circle.com/)
3. **Other EVM Testnets**: Bridge from Sepolia or use network-specific faucets

## Cross-Chain Transfer Support

### Circle's CCTP (Cross-Chain Transfer Protocol)
Circle's CCTP enables native USDC transfers between supported chains:
- Ethereum ↔ Polygon
- Ethereum ↔ Arbitrum
- Ethereum ↔ Base
- Ethereum ↔ Optimism
- Cross-transfers between L2s

### NEAR Bridge Integration
For NEAR Protocol integration, we use:
- **Rainbow Bridge**: For Ethereum ↔ NEAR transfers
- **Bridge Connector**: `bridge-connector.testnet`

## Configuration Files

### 1. `usdc-addresses.json`
Central configuration file containing all official USDC addresses across networks.

### 2. `frontend-config.js`
Frontend configuration with utility functions:
- `getUsdcAddress(chainId, useMainnet)` - Get USDC address for specific chain
- `getSupportedChainsWithUsdc(useMainnet)` - List all chains with USDC support
- `isValidUsdcAddress(address, chainId)` - Validate USDC address format

### 3. Smart Contract Configuration
Contracts are initialized with the appropriate USDC contract address:
```bash
# CTF Contract
"usdc_contract": "3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af"

# Solver Contract  
"usdc_contract": "3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af"
```

## Security Considerations

1. **Address Verification**: All addresses are verified against official Circle documentation
2. **No Hardcoding**: USDC addresses are configurable and not hardcoded in contract logic
3. **Validation**: Address format validation for both NEAR and EVM chains
4. **Mainnet Ready**: Configuration includes both testnet and mainnet addresses

## Testing Strategy

1. **Use Real USDC**: Test with actual USDC tokens from faucets
2. **Cross-Chain Testing**: Verify transfers between supported networks
3. **Bridge Testing**: Test NEAR ↔ EVM bridge functionality
4. **Production Readiness**: Same token standard used in production

## Updating USDC Addresses

To update USDC addresses:
1. Check Circle's official documentation
2. Update `usdc-addresses.json`
3. Update `frontend-config.js` 
4. Update deployment scripts (`deploy.sh`)
5. Redeploy contracts if addresses change

## Resources

- [Circle USDC Contract Addresses](https://developers.circle.com/stablecoins/usdc-contract-addresses)
- [Circle CCTP Documentation](https://developers.circle.com/stablecoins/cctp)
- [Circle Testnet Faucet](https://faucet.circle.com/)
- [NEAR Rainbow Bridge](https://near.org/bridge/)