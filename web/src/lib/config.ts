// Configuration for NEAR Protocol integration
export const nearConfig = {
  networkId: 'testnet',
  nodeUrl: 'https://rpc.testnet.near.org',
  walletUrl: 'https://wallet.testnet.near.org',
  helperUrl: 'https://helper.testnet.near.org',
  explorerUrl: 'https://explorer.testnet.near.org',
  contracts: {
    verifier: 'verifier.ashpk20.testnet',
    solver: 'solver.ashpk20.testnet',
    smartWallet: 'smart-wallet.ashpk20.testnet',
    monitor: 'monitor.ashpk20.testnet',
    ctf: 'ctf3.ashpk20.testnet',
    resolver: 'resolver.ashpk20.testnet',
    usdcContract: '3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af',
    // Use a real testnet contract for testing wallet connection
    testContract: 'guest-book.testnet',
  },
};
