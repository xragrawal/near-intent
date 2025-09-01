// 🌉 Cross-Chain Bridge Relayer Service
// Handles bridge requests from smart contracts using NEAR Bridge SDK JS
// https://github.com/Near-One/bridge-sdk-js

import { 
    setNetwork, 
    getClient, 
    omniTransfer, 
    OmniBridgeAPI,
    omniAddress,
    ChainKind 
} from 'omni-bridge-sdk';
import { connect, keyStores, WalletConnection } from 'near-api-js';
import { providers } from 'ethers';

/**
 * Bridge Relayer Service
 * Listens to smart contract events and processes bridge requests
 */
class BridgeRelayerService {
    constructor(config) {
        this.config = config;
        this.api = new OmniBridgeAPI();
        this.isRunning = false;
        this.pendingRequests = new Map();
        
        // Initialize network
        setNetwork(config.near.network);
        
        // Setup NEAR connection
        this.initializeNearConnection();
    }

    /**
     * Initialize NEAR connection for the relayer
     */
    async initializeNearConnection() {
        const keyStore = new keyStores.InMemoryKeyStore();
        
        this.nearConfig = {
            networkId: this.config.near.network,
            keyStore: keyStore,
            nodeUrl: this.config.near.nodeUrl,
            walletUrl: this.config.near.walletUrl,
            helperUrl: this.config.near.helperUrl,
            explorerUrl: this.config.near.explorerUrl,
        };

        this.near = await connect(this.nearConfig);
        this.account = await this.near.account(this.config.relayer.accountId);
        
        console.log(`🔗 Bridge relayer connected to NEAR as: ${this.config.relayer.accountId}`);
    }

    /**
     * Start the relayer service
     */
    async start() {
        if (this.isRunning) {
            console.log('⚠️ Relayer service already running');
            return;
        }

        this.isRunning = true;
        console.log('🚀 Starting bridge relayer service...');

        // Start listening for bridge requests from smart contracts
        await this.startEventListener();
        
        // Start status monitoring loop
        this.startStatusMonitoring();
        
        console.log('✅ Bridge relayer service started successfully');
    }

    /**
     * Stop the relayer service
     */
    async stop() {
        this.isRunning = false;
        console.log('🛑 Bridge relayer service stopped');
    }

    /**
     * Listen for bridge request events from verifier contract
     */
    async startEventListener() {
        const pollInterval = this.config.relayer.pollInterval || 5000; // 5 seconds

        const eventListener = async () => {
            if (!this.isRunning) return;

            try {
                // Query the verifier contract for pending bridge requests
                const pendingRequests = await this.account.viewFunction({
                    contractId: this.config.contracts.verifier,
                    methodName: 'get_pending_bridge_requests',
                    args: {}
                });

                // Process each pending request
                for (const request of pendingRequests) {
                    if (!this.pendingRequests.has(request.request_id)) {
                        console.log(`📨 New bridge request: ${request.request_id}`);
                        await this.processBridgeRequest(request);
                    }
                }

            } catch (error) {
                console.error('❌ Error polling for bridge requests:', error);
            }

            // Schedule next poll
            if (this.isRunning) {
                setTimeout(eventListener, pollInterval);
            }
        };

        // Start polling
        eventListener();
    }

    /**
     * Process a bridge request from the smart contract
     */
    async processBridgeRequest(request) {
        try {
            this.pendingRequests.set(request.request_id, {
                ...request,
                status: 'processing',
                startedAt: Date.now()
            });

            console.log(`🌉 Processing bridge request:`, {
                requestId: request.request_id,
                type: request.bridge_type,
                sourceChain: request.source_chain_id,
                amount: request.amount,
                user: request.user_address
            });

            let result;
            
            if (request.bridge_type === 'to_near') {
                result = await this.handleBridgeToNear(request);
            } else if (request.bridge_type === 'from_near') {
                result = await this.handleBridgeFromNear(request);
            } else {
                throw new Error(`Unsupported bridge type: ${request.bridge_type}`);
            }

            // Update smart contract with bridge result
            await this.updateBridgeStatus(request.request_id, 'completed', result);
            
            console.log(`✅ Bridge request completed: ${request.request_id}`);

        } catch (error) {
            console.error(`❌ Bridge request failed: ${request.request_id}`, error);
            
            // Update smart contract with failure
            await this.updateBridgeStatus(request.request_id, 'failed', {
                error: error.message,
                code: error.code || 'BRIDGE_ERROR'
            });
        }
    }

    /**
     * Handle bridge to NEAR (from external chain)
     */
    async handleBridgeToNear(request) {
        const { source_chain_id, token_address, amount, user_address, near_recipient } = request;

        // 1. Get fee estimate
        const feeEstimate = await this.api.getFee(
            `${this.getChainPrefix(source_chain_id)}:${user_address}`,
            `near:${near_recipient}`,
            `${this.getChainPrefix(source_chain_id)}:${token_address}`
        );

        console.log(`💰 Bridge fees estimated:`, feeEstimate);

        // 2. Prepare transfer parameters
        const transfer = {
            tokenAddress: omniAddress(this.getChainKind(source_chain_id), token_address),
            amount: BigInt(amount),
            recipient: omniAddress(ChainKind.Near, near_recipient),
            fee: BigInt(feeEstimate.transferred_token_fee),
            nativeFee: BigInt(feeEstimate.native_token_fee || '0')
        };

        // 3. Get source chain client
        const sourceClient = await getClient(this.getChainKind(source_chain_id));
        
        // 4. Initiate bridge transfer
        // Note: In production, you'd need proper wallet/signer setup for the source chain
        const bridgeResult = await omniTransfer(sourceClient, transfer);

        // 5. Monitor transfer completion
        const completion = await this.monitorTransferCompletion(
            this.getChainKind(source_chain_id),
            bridgeResult.nonce,
            300000 // 5 minutes timeout
        );

        return {
            bridgeTransactionHash: bridgeResult.transactionHash,
            nearTransactionHash: completion.nearTxHash,
            nonce: bridgeResult.nonce,
            bridgedAmount: completion.amount,
            fees: feeEstimate
        };
    }

    /**
     * Handle bridge from NEAR (to external chain)
     */
    async handleBridgeFromNear(request) {
        const { target_chain_id, token_address, amount, near_sender, target_recipient } = request;

        // 1. Get fee estimate
        const feeEstimate = await this.api.getFee(
            `near:${near_sender}`,
            `${this.getChainPrefix(target_chain_id)}:${target_recipient}`,
            `near:${token_address}`
        );

        console.log(`💰 Return bridge fees estimated:`, feeEstimate);

        // 2. Prepare transfer parameters
        const transfer = {
            tokenAddress: omniAddress(ChainKind.Near, token_address),
            amount: BigInt(amount),
            recipient: omniAddress(this.getChainKind(target_chain_id), target_recipient),
            fee: BigInt(feeEstimate.transferred_token_fee),
            nativeFee: BigInt(feeEstimate.native_token_fee || '0')
        };

        // 3. Initiate bridge transfer from NEAR
        const bridgeResult = await omniTransfer(this.account, transfer);

        // 4. Monitor transfer completion
        const completion = await this.monitorTransferCompletion(
            ChainKind.Near,
            bridgeResult.nonce,
            300000 // 5 minutes timeout
        );

        return {
            nearTransactionHash: bridgeResult.transactionHash,
            targetTransactionHash: completion.targetTxHash,
            nonce: bridgeResult.nonce,
            returnedAmount: completion.amount,
            fees: feeEstimate
        };
    }

    /**
     * Monitor transfer completion with status polling
     */
    async monitorTransferCompletion(sourceChain, nonce, timeoutMs) {
        const startTime = Date.now();
        const pollInterval = 10000; // 10 seconds

        while (Date.now() - startTime < timeoutMs) {
            try {
                const status = await this.api.getTransferStatus(sourceChain, nonce);
                
                console.log(`🔄 Transfer status: ${status.status} (nonce: ${nonce})`);

                if (status.status === 'completed') {
                    return {
                        nearTxHash: status.nearTxHash,
                        targetTxHash: status.targetTxHash,
                        amount: status.amount,
                        completedAt: Date.now()
                    };
                }

                if (status.status === 'failed') {
                    throw new Error(`Bridge transfer failed: ${status.error}`);
                }

                // Wait before next poll
                await new Promise(resolve => setTimeout(resolve, pollInterval));

            } catch (error) {
                console.warn(`⚠️ Status check failed, retrying...`, error.message);
                await new Promise(resolve => setTimeout(resolve, pollInterval));
            }
        }

        throw new Error(`Transfer monitoring timeout after ${timeoutMs}ms`);
    }

    /**
     * Update bridge status in the smart contract
     */
    async updateBridgeStatus(requestId, status, result) {
        try {
            await this.account.functionCall({
                contractId: this.config.contracts.verifier,
                methodName: 'update_bridge_request_status',
                args: {
                    request_id: requestId,
                    status: status,
                    result: result
                },
                gas: '100000000000000' // 100 TGas
            });

            console.log(`📝 Updated bridge status: ${requestId} -> ${status}`);

        } catch (error) {
            console.error(`❌ Failed to update bridge status: ${requestId}`, error);
        }
    }

    /**
     * Start monitoring existing transfers
     */
    startStatusMonitoring() {
        const monitorInterval = 30000; // 30 seconds

        const monitor = async () => {
            if (!this.isRunning) return;

            try {
                // Check status of pending requests
                for (const [requestId, request] of this.pendingRequests) {
                    if (request.status === 'processing' && request.nonce) {
                        const status = await this.api.getTransferStatus(
                            request.sourceChain, 
                            request.nonce
                        );

                        if (status.status === 'completed' || status.status === 'failed') {
                            this.pendingRequests.delete(requestId);
                        }
                    }

                    // Clean up old requests (older than 1 hour)
                    if (Date.now() - request.startedAt > 3600000) {
                        this.pendingRequests.delete(requestId);
                    }
                }

            } catch (error) {
                console.error('❌ Error in status monitoring:', error);
            }

            // Schedule next monitoring
            if (this.isRunning) {
                setTimeout(monitor, monitorInterval);
            }
        };

        // Start monitoring
        monitor();
    }

    /**
     * Helper: Get chain prefix for omni addresses
     */
    getChainPrefix(chainId) {
        const chainMap = {
            1: 'eth',      // Ethereum
            137: 'polygon', // Polygon
            42161: 'arb',  // Arbitrum
            10: 'opt',     // Optimism
            8453: 'base'   // Base
        };
        return chainMap[chainId] || 'eth';
    }

    /**
     * Helper: Get ChainKind enum for bridge SDK
     */
    getChainKind(chainId) {
        const chainKindMap = {
            1: ChainKind.Eth,
            137: ChainKind.Polygon,
            42161: ChainKind.Arb,
            10: ChainKind.Opt,
            8453: ChainKind.Base
        };
        return chainKindMap[chainId] || ChainKind.Eth;
    }
}

// Factory function to create and configure the relayer service
export function createBridgeRelayer(customConfig = {}) {
    const defaultConfig = {
        near: {
            network: 'testnet',
            nodeUrl: 'https://rpc.testnet.near.org',
            walletUrl: 'https://wallet.testnet.near.org',
            helperUrl: 'https://helper.testnet.near.org',
            explorerUrl: 'https://explorer.testnet.near.org'
        },
        contracts: {
            verifier: 'verifier.your-account.testnet',
            solver: 'solver.your-account.testnet'
        },
        relayer: {
            accountId: 'bridge-relayer.your-account.testnet',
            pollInterval: 5000, // 5 seconds
            maxRetries: 3
        }
    };

    const config = { ...defaultConfig, ...customConfig };
    return new BridgeRelayerService(config);
}

export default BridgeRelayerService;