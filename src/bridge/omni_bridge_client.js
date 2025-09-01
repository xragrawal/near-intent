// 🌉 NEAR Omni-Bridge JavaScript Client
// Uses NEAR-One/omni-bridge for off-chain bridge operations
// https://github.com/Near-One/omni-bridge

import { OmniBridge, BridgeConfig } from '@near-one/omni-bridge';
import { providers, utils } from 'ethers';

/**
 * Off-chain bridge client for cross-chain prediction marketplace
 * Handles all bridge operations outside of smart contracts
 */
class CrossChainBridgeClient {
    constructor(config) {
        this.config = config;
        this.omniBridge = new OmniBridge(config);
        this.providers = this.initializeProviders();
    }

    /**
     * Initialize RPC providers for supported chains
     */
    initializeProviders() {
        return {
            1: new providers.JsonRpcProvider(this.config.ethereum.rpcUrl),     // Ethereum
            137: new providers.JsonRpcProvider(this.config.polygon.rpcUrl),    // Polygon
            42161: new providers.JsonRpcProvider(this.config.arbitrum.rpcUrl), // Arbitrum
            10: new providers.JsonRpcProvider(this.config.optimism.rpcUrl),    // Optimism
            8453: new providers.JsonRpcProvider(this.config.base.rpcUrl),      // Base
        };
    }

    /**
     * Bridge tokens from source chain to NEAR for prediction market participation
     * @param {Object} bridgeParams - Bridge transaction parameters
     * @param {number} bridgeParams.sourceChainId - Source chain ID
     * @param {string} bridgeParams.sourceUser - Source user address (0x...)
     * @param {string} bridgeParams.tokenAddress - Token contract address
     * @param {string} bridgeParams.amount - Amount to bridge (in token decimals)
     * @param {string} bridgeParams.nearRecipient - NEAR account to receive tokens
     * @param {Object} bridgeParams.intentParams - Prediction intent parameters
     */
    async bridgeToNearForPrediction(bridgeParams) {
        try {
            console.log(`🌉 Initiating bridge from chain ${bridgeParams.sourceChainId} to NEAR...`);
            
            // 1. Validate bridge parameters
            await this.validateBridgeParams(bridgeParams);
            
            // 2. Check token balance and allowance on source chain
            await this.checkTokenBalance(bridgeParams);
            
            // 3. Estimate bridge fees
            const bridgeFees = await this.estimateBridgeFees(bridgeParams);
            console.log(`Bridge fees estimated:`, bridgeFees);
            
            // 4. Execute bridge transaction to NEAR
            const bridgeResult = await this.omniBridge.bridgeToNear({
                sourceChainId: bridgeParams.sourceChainId,
                tokenAddress: bridgeParams.tokenAddress,
                amount: bridgeParams.amount,
                recipient: bridgeParams.nearRecipient,
                memo: JSON.stringify({
                    type: 'prediction_market',
                    intent: bridgeParams.intentParams,
                    return_address: bridgeParams.sourceUser
                })
            });
            
            console.log(`✅ Bridge initiated: ${bridgeResult.transactionHash}`);
            
            // 5. Monitor bridge completion
            const completionResult = await this.monitorBridgeCompletion(bridgeResult);
            
            return {
                success: true,
                bridgeTransactionHash: bridgeResult.transactionHash,
                nearTransactionHash: completionResult.nearTxHash,
                bridgedAmount: completionResult.amount,
                fees: bridgeFees
            };
            
        } catch (error) {
            console.error('Bridge to NEAR failed:', error);
            return {
                success: false,
                error: error.message,
                code: error.code || 'BRIDGE_FAILED'
            };
        }
    }

    /**
     * Bridge winnings back to source chain after market resolution
     * @param {Object} returnParams - Return bridge parameters
     */
    async bridgeWinningsToSource(returnParams) {
        try {
            console.log(`🎯 Returning winnings to chain ${returnParams.targetChainId}...`);
            
            // 1. Validate return parameters
            await this.validateReturnParams(returnParams);
            
            // 2. Execute return bridge from NEAR
            const returnResult = await this.omniBridge.bridgeFromNear({
                targetChainId: returnParams.targetChainId,
                tokenAddress: returnParams.targetTokenAddress,
                amount: returnParams.amount,
                recipient: returnParams.targetUser,
                memo: JSON.stringify({
                    type: 'prediction_winnings',
                    market_id: returnParams.marketId,
                    original_intent: returnParams.intentId
                })
            });
            
            console.log(`✅ Return bridge initiated: ${returnResult.transactionHash}`);
            
            // 3. Monitor return completion
            const completionResult = await this.monitorReturnCompletion(returnResult);
            
            return {
                success: true,
                nearTransactionHash: returnResult.transactionHash,
                targetTransactionHash: completionResult.targetTxHash,
                returnedAmount: completionResult.amount
            };
            
        } catch (error) {
            console.error('Return bridge failed:', error);
            return {
                success: false,
                error: error.message,
                code: error.code || 'RETURN_BRIDGE_FAILED'
            };
        }
    }

    /**
     * Validate bridge parameters
     */
    async validateBridgeParams(params) {
        // Check supported chains
        if (!this.providers[params.sourceChainId]) {
            throw new Error(`Unsupported source chain: ${params.sourceChainId}`);
        }
        
        // Validate addresses
        if (!utils.isAddress(params.sourceUser)) {
            throw new Error(`Invalid source user address: ${params.sourceUser}`);
        }
        
        if (!utils.isAddress(params.tokenAddress)) {
            throw new Error(`Invalid token address: ${params.tokenAddress}`);
        }
        
        // Validate amount
        if (!params.amount || params.amount === '0') {
            throw new Error('Invalid bridge amount');
        }
        
        // Validate NEAR recipient
        if (!params.nearRecipient || !params.nearRecipient.endsWith('.near')) {
            throw new Error(`Invalid NEAR recipient: ${params.nearRecipient}`);
        }
    }

    /**
     * Check token balance and allowance
     */
    async checkTokenBalance(params) {
        const provider = this.providers[params.sourceChainId];
        
        // Create token contract instance
        const tokenContract = new ethers.Contract(
            params.tokenAddress,
            ['function balanceOf(address) view returns (uint256)',
             'function allowance(address,address) view returns (uint256)'],
            provider
        );
        
        // Check balance
        const balance = await tokenContract.balanceOf(params.sourceUser);
        if (balance.lt(params.amount)) {
            throw new Error(`Insufficient token balance. Required: ${params.amount}, Available: ${balance.toString()}`);
        }
        
        // Check allowance to bridge contract
        const bridgeContract = await this.omniBridge.getBridgeContract(params.sourceChainId);
        const allowance = await tokenContract.allowance(params.sourceUser, bridgeContract.address);
        
        if (allowance.lt(params.amount)) {
            throw new Error(`Insufficient token allowance. Required: ${params.amount}, Approved: ${allowance.toString()}`);
        }
        
        console.log(`✅ Token balance and allowance verified`);
    }

    /**
     * Estimate bridge fees
     */
    async estimateBridgeFees(params) {
        const feeEstimate = await this.omniBridge.estimateFees({
            sourceChainId: params.sourceChainId,
            targetChainId: 0, // NEAR
            tokenAddress: params.tokenAddress,
            amount: params.amount
        });
        
        return {
            sourceFee: feeEstimate.sourceFee,
            bridgeFee: feeEstimate.bridgeFee,
            targetFee: feeEstimate.targetFee,
            totalFee: feeEstimate.totalFee
        };
    }

    /**
     * Monitor bridge completion with retries and timeout
     */
    async monitorBridgeCompletion(bridgeResult, timeoutMs = 300000) { // 5 minutes
        const startTime = Date.now();
        const checkInterval = 10000; // 10 seconds
        
        while (Date.now() - startTime < timeoutMs) {
            try {
                const status = await this.omniBridge.getBridgeStatus(bridgeResult.transactionHash);
                
                if (status.completed) {
                    console.log(`✅ Bridge completed: ${status.nearTxHash}`);
                    return {
                        nearTxHash: status.nearTxHash,
                        amount: status.amount,
                        completedAt: status.completedAt
                    };
                }
                
                if (status.failed) {
                    throw new Error(`Bridge failed: ${status.failureReason}`);
                }
                
                console.log(`🔄 Bridge in progress... Status: ${status.status}`);
                await new Promise(resolve => setTimeout(resolve, checkInterval));
                
            } catch (error) {
                if (Date.now() - startTime >= timeoutMs - checkInterval) {
                    throw new Error(`Bridge monitoring timeout after ${timeoutMs}ms`);
                }
                console.warn(`Bridge status check failed, retrying...`, error.message);
                await new Promise(resolve => setTimeout(resolve, checkInterval));
            }
        }
        
        throw new Error(`Bridge completion timeout after ${timeoutMs}ms`);
    }

    /**
     * Monitor return bridge completion
     */
    async monitorReturnCompletion(returnResult, timeoutMs = 300000) {
        // Similar monitoring logic for return bridge
        const startTime = Date.now();
        const checkInterval = 10000;
        
        while (Date.now() - startTime < timeoutMs) {
            try {
                const status = await this.omniBridge.getReturnBridgeStatus(returnResult.transactionHash);
                
                if (status.completed) {
                    console.log(`✅ Return bridge completed: ${status.targetTxHash}`);
                    return {
                        targetTxHash: status.targetTxHash,
                        amount: status.amount,
                        completedAt: status.completedAt
                    };
                }
                
                if (status.failed) {
                    throw new Error(`Return bridge failed: ${status.failureReason}`);
                }
                
                console.log(`🔄 Return bridge in progress... Status: ${status.status}`);
                await new Promise(resolve => setTimeout(resolve, checkInterval));
                
            } catch (error) {
                if (Date.now() - startTime >= timeoutMs - checkInterval) {
                    throw new Error(`Return bridge monitoring timeout after ${timeoutMs}ms`);
                }
                console.warn(`Return bridge status check failed, retrying...`, error.message);
                await new Promise(resolve => setTimeout(resolve, checkInterval));
            }
        }
        
        throw new Error(`Return bridge completion timeout after ${timeoutMs}ms`);
    }

    /**
     * Get bridge status for a given transaction
     */
    async getBridgeStatus(transactionHash) {
        return await this.omniBridge.getBridgeStatus(transactionHash);
    }

    /**
     * Validate return bridge parameters
     */
    async validateReturnParams(params) {
        if (!this.providers[params.targetChainId]) {
            throw new Error(`Unsupported target chain: ${params.targetChainId}`);
        }
        
        if (!utils.isAddress(params.targetUser)) {
            throw new Error(`Invalid target user address: ${params.targetUser}`);
        }
        
        if (!params.amount || params.amount === '0') {
            throw new Error('Invalid return amount');
        }
    }
}

// Factory function to create bridge client with default configuration
export function createBridgeClient(customConfig = {}) {
    const defaultConfig = {
        ethereum: {
            rpcUrl: process.env.ETHEREUM_RPC_URL || 'https://eth-sepolia.g.alchemy.com/v2/demo',
            chainId: 1
        },
        polygon: {
            rpcUrl: process.env.POLYGON_RPC_URL || 'https://polygon-mumbai.g.alchemy.com/v2/demo', 
            chainId: 137
        },
        arbitrum: {
            rpcUrl: process.env.ARBITRUM_RPC_URL || 'https://arb-sepolia.g.alchemy.com/v2/demo',
            chainId: 42161
        },
        optimism: {
            rpcUrl: process.env.OPTIMISM_RPC_URL || 'https://opt-sepolia.g.alchemy.com/v2/demo',
            chainId: 10
        },
        base: {
            rpcUrl: process.env.BASE_RPC_URL || 'https://base-sepolia.g.alchemy.com/v2/demo',
            chainId: 8453
        },
        near: {
            networkId: process.env.NEAR_NETWORK || 'testnet',
            nodeUrl: 'https://rpc.testnet.near.org',
            bridgeContract: process.env.NEAR_BRIDGE_CONTRACT || 'bridge.testnet'
        },
        bridge: {
            confirmationBlocks: {
                1: 12,    // Ethereum
                137: 20,  // Polygon
                42161: 1, // Arbitrum
                10: 1,    // Optimism  
                8453: 1   // Base
            },
            maxRetries: 3,
            timeoutMs: 300000 // 5 minutes
        }
    };
    
    const config = { ...defaultConfig, ...customConfig };
    return new CrossChainBridgeClient(config);
}

export default CrossChainBridgeClient;