// 🎯 Frontend Configuration Template
// Workshop-aligned deployment configuration

// Load deployment summary if available
let deploymentConfig = {};
try {
  // This would be loaded from your deployment-summary.json in a real app
  deploymentConfig = require('./deployment-summary.json');
} catch (e) {
  console.warn('deployment-summary.json not found, using manual configuration');
}

// NEAR Network Configuration
export const nearConfig = {
  // Network settings
  networkId: 'testnet',
  nodeUrl: 'https://rpc.testnet.near.org',
  walletUrl: 'https://wallet.testnet.near.org',
  helperUrl: 'https://helper.testnet.near.org',
  explorerUrl: 'https://explorer.testnet.near.org',
  
  // Contract addresses (automatically populated from deployment)
  contracts: {
    verifier: deploymentConfig.contracts?.verifier || 'verifier.YOUR_ACCOUNT.testnet',
    solver: deploymentConfig.contracts?.solver || 'solver.YOUR_ACCOUNT.testnet',
    smartWallet: deploymentConfig.contracts?.smartWallet || 'smart-wallet.YOUR_ACCOUNT.testnet',
    monitor: deploymentConfig.contracts?.monitor || 'monitor.YOUR_ACCOUNT.testnet',
    ctf: deploymentConfig.contracts?.ctf || 'ctf.YOUR_ACCOUNT.testnet',
    resolver: deploymentConfig.contracts?.resolver || 'resolver.YOUR_ACCOUNT.testnet',
    usdcContract: deploymentConfig.contracts?.usdcContract || '3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af', // Official Circle USDC testnet
  },
  
  // Cross-chain configuration with official Circle USDC contracts
  crossChain: {
    supportedChains: [
      {
        chainId: 11155111, // Ethereum Sepolia
        name: 'Ethereum Sepolia',
        rpcUrl: 'https://eth-sepolia.g.alchemy.com/v2/YOUR_API_KEY',
        blockTime: 12000,
        confirmations: 12,
        usdcContract: '0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238', // Official Circle USDC Sepolia
        mainnet: {
          chainId: 1,
          usdcContract: '0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48' // Ethereum mainnet USDC
        }
      },
      {
        chainId: 80002, // Polygon Amoy (new testnet)
        name: 'Polygon Amoy',
        rpcUrl: 'https://polygon-amoy.g.alchemy.com/v2/YOUR_API_KEY',
        blockTime: 2000,
        confirmations: 20,
        usdcContract: '0x41E94Eb019C0762f9Bfcf9Fb1E58725BfB0e7582', // Official Circle USDC Amoy
        mainnet: {
          chainId: 137,
          usdcContract: '0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359' // Polygon mainnet USDC
        }
      },
      {
        chainId: 421614, // Arbitrum Sepolia
        name: 'Arbitrum Sepolia',
        rpcUrl: 'https://arb-sepolia.g.alchemy.com/v2/YOUR_API_KEY',
        blockTime: 1000,
        confirmations: 1,
        usdcContract: '0x75faf114eafb1BDbe2F0316DF893fd58CE46AA4d', // Official Circle USDC Arbitrum Sepolia
        mainnet: {
          chainId: 42161,
          usdcContract: '0xaf88d065e77c8cC2239327C5EDb3A432268e5831' // Arbitrum mainnet USDC
        }
      },
      {
        chainId: 84532, // Base Sepolia
        name: 'Base Sepolia',
        rpcUrl: 'https://base-sepolia.g.alchemy.com/v2/YOUR_API_KEY',
        blockTime: 2000,
        confirmations: 1,
        usdcContract: '0x036CbD53842c5426634e7929541eC2318f3dCF7e', // Official Circle USDC Base Sepolia
        mainnet: {
          chainId: 8453,
          usdcContract: '0x833589fCD6eDb6eDb6E08f4c7C32D4f71b54bdA02913' // Base mainnet USDC
        }
      },
      {
        chainId: 11155420, // OP Sepolia
        name: 'Optimism Sepolia',
        rpcUrl: 'https://opt-sepolia.g.alchemy.com/v2/YOUR_API_KEY',
        blockTime: 2000,
        confirmations: 1,
        usdcContract: '0x5fd84259d66Cd46123540766Be93DFE6D43130D7', // Official Circle USDC OP Sepolia
        mainnet: {
          chainId: 10,
          usdcContract: '0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85' // Optimism mainnet USDC
        }
      }
    ],
    // NEAR Protocol
    near: {
      testnet: {
        networkId: 'testnet',
        usdcContract: '3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af'
      },
      mainnet: {
        networkId: 'mainnet',
        usdcContract: '17208628f84f5d6ad33f0da3bbbeb27ffcb398eac501a31bd6ad2011e36133a1'
      }
    },
    bridgeConnector: 'bridge-connector.testnet',
  },
  
  // Smart Wallet SDK Configuration
  smartWallet: {
    sessionDuration: 3600000000000, // 1 hour in nanoseconds
    maxAmountPerIntent: '100000000', // 0.1 NEAR in yoctoNEAR
    maxTotalAmount: '1000000000', // 1 NEAR in yoctoNEAR
    gaslessEnabled: true,
    allowedIntentTypes: ['BuyShares', 'SellShares'],
  },
  
  // Application settings
  app: {
    name: 'Cross-Chain Prediction Market',
    version: '1.0.0',
    minBetAmount: deploymentConfig.configuration?.minBetAmount || '1000000',
    maxBetAmount: deploymentConfig.configuration?.maxBetAmount || '1000000000000',
    platformFeeBps: deploymentConfig.configuration?.platformFeeBps || 100,
    solverFeeBps: deploymentConfig.configuration?.solverFeeBps || 50,
  }
};

// Environment-specific overrides
if (process.env.NODE_ENV === 'development') {
  // Development overrides
  nearConfig.app.debugMode = true;
  nearConfig.smartWallet.sessionDuration = 7200000000000; // 2 hours for dev
}

// Workshop-aligned Smart Wallet SDK Configuration
export const smartWalletConfig = {
  // Frontend SDK settings
  sdk: {
    autoConnect: true,
    persistSessions: true,
    progressTracking: true,
    errorRecovery: true,
  },
  
  // Session management
  sessions: {
    maxConcurrent: 3,
    refreshThreshold: 300000000000, // 5 minutes before expiry
    autoRefresh: true,
  },
  
  // Cross-chain settings
  crossChain: {
    monitoringEnabled: true,
    progressUpdatesInterval: 5000, // 5 seconds
    maxRetries: 3,
    timeoutMs: 300000, // 5 minutes
  }
};

// Contract method configurations
export const contractMethods = {
  verifier: {
    viewMethods: [
      'get_platform_config',
      'get_registered_solvers',
      'get_markets_count',
      'get_bridge_stats',
      'is_bridge_paused',
      'get_bridge_security_config'
    ],
    changeMethods: [
      'create_market',
      'verify_intent',
      'verify_and_solve_cross_chain',
      'register_solver',
      'configure_bridge',
      'emergency_pause_bridge'
    ]
  },
  
  solver: {
    viewMethods: [
      'is_cross_chain_enabled',
      'get_bridge_fee_bps',
      'get_execution_stats'
    ],
    changeMethods: [
      'solve_intent',
      'handle_cross_chain_intent',
      'set_monitor_contract',
      'configure_omni_connector'
    ]
  },
  
  smartWallet: {
    viewMethods: [
      'get_linked_accounts_count',
      'get_active_sessions_count',
      'get_cross_chain_account',
      'get_session',
      'get_user_permissions'
    ],
    changeMethods: [
      'link_cross_chain_account',
      'create_session',
      'execute_intent_with_session',
      'revoke_session',
      'update_permissions'
    ]
  },
  
  monitor: {
    viewMethods: [
      'get_monitoring_stats',
      'get_transaction_progress',
      'get_active_transactions_count'
    ],
    changeMethods: [
      'start_tracking',
      'update_progress',
      'handle_completion',
      'retry_failed_transaction'
    ]
  }
};

// Gas configuration for different operations
export const gasConfig = {
  // Standard operations
  viewCall: '30000000000000', // 30 TGas
  simpleCall: '50000000000000', // 50 TGas
  
  // Intent operations
  verifyIntent: '100000000000000', // 100 TGas
  solveIntent: '200000000000000', // 200 TGas
  crossChainIntent: '300000000000000', // 300 TGas
  
  // Smart Wallet operations
  createSession: '50000000000000', // 50 TGas
  executeWithSession: '150000000000000', // 150 TGas
  
  // Administrative operations
  registerSolver: '30000000000000', // 30 TGas
  configureBridge: '30000000000000', // 30 TGas
  emergencyPause: '30000000000000', // 30 TGas
};

// Utility function to get contract address
export function getContractAddress(contractName) {
  const address = nearConfig.contracts[contractName];
  if (!address || address.includes('YOUR_ACCOUNT')) {
    throw new Error(`Contract ${contractName} not configured. Please run deployment first.`);
  }
  return address;
}

// Utility function to check if deployment is ready
export function isDeploymentReady() {
  const requiredContracts = ['verifier', 'solver', 'smartWallet', 'monitor'];
  return requiredContracts.every(contract => {
    const address = nearConfig.contracts[contract];
    return address && !address.includes('YOUR_ACCOUNT');
  });
}

// Utility function to get USDC contract address for a specific chain
export function getUsdcAddress(chainId, useMainnet = false) {
  // Handle NEAR separately
  if (chainId === 'near') {
    return useMainnet 
      ? nearConfig.crossChain.near.mainnet.usdcContract
      : nearConfig.crossChain.near.testnet.usdcContract;
  }
  
  // Handle EVM chains
  const chain = nearConfig.crossChain.supportedChains.find(c => c.chainId === chainId);
  if (!chain) {
    throw new Error(`Chain ${chainId} not supported`);
  }
  
  return useMainnet ? chain.mainnet.usdcContract : chain.usdcContract;
}

// Utility function to get all supported chains with USDC addresses
export function getSupportedChainsWithUsdc(useMainnet = false) {
  const chains = nearConfig.crossChain.supportedChains.map(chain => ({
    chainId: chain.chainId,
    name: chain.name,
    usdcContract: useMainnet ? chain.mainnet.usdcContract : chain.usdcContract,
    blockTime: chain.blockTime,
    confirmations: chain.confirmations
  }));
  
  // Add NEAR
  const nearNetwork = useMainnet ? nearConfig.crossChain.near.mainnet : nearConfig.crossChain.near.testnet;
  chains.push({
    chainId: 'near',
    name: useMainnet ? 'NEAR Mainnet' : 'NEAR Testnet',
    usdcContract: nearNetwork.usdcContract,
    blockTime: 1000, // ~1 second
    confirmations: 1
  });
  
  return chains;
}

// Utility function to validate USDC contract address format
export function isValidUsdcAddress(address, chainId) {
  if (chainId === 'near') {
    // NEAR contract addresses are 64-character hex strings
    return /^[a-f0-9]{64}$/.test(address);
  } else {
    // EVM addresses are 42-character hex strings (0x + 40 chars)
    return /^0x[a-fA-F0-9]{40}$/.test(address);
  }
}

export default nearConfig;