/**
 * Frontend Smart Wallet SDK
 * Handles UX, key management, and user interactions
 * Workshop-aligned approach: Frontend as "User's Agent"
 */

class SmartWalletSDK {
    constructor(nearConfig, smartWalletContract) {
        this.near = new Near(nearConfig);
        this.walletContract = smartWalletContract;
        this.sessionKeys = new Map();
        this.activeSession = null;
    }

    /**
     * Link cross-chain account (one-time setup)
     * Frontend handles signature generation, backend handles verification
     */
    async linkCrossChainAccount(sourceAddress, chainId) {
        // 1. Generate signature proof (frontend)
        const message = `Link ${sourceAddress} on chain ${chainId} to NEAR`;
        const signature = await this.signMessage(message, chainId);
        
        // 2. Submit to backend for verification and storage
        const nearAccount = await this.walletContract.link_cross_chain_account(
            sourceAddress,
            chainId,
            signature
        );
        
        console.log(`✅ Linked ${sourceAddress} -> ${nearAccount}`);
        return nearAccount;
    }

    /**
     * Create session for gasless transactions
     * Frontend manages session keys, backend stores permissions
     */
    async createSession(permissions, duration = 3600000) { // 1 hour default
        // 1. Generate session key pair (frontend)
        const sessionKey = await this.generateSessionKey();
        
        // 2. Create session on backend contract
        const sessionId = await this.walletContract.create_session(
            this.account.accountId,
            permissions,
            duration
        );
        
        // 3. Store session key locally
        this.sessionKeys.set(sessionId, sessionKey);
        this.activeSession = sessionId;
        
        console.log(`🔑 Created session ${sessionId} with gasless permissions`);
        return sessionId;
    }

    /**
     * Execute cross-chain intent with session
     * Frontend orchestrates UX, backend handles cross-chain logic
     */
    async executeCrossChainIntent(intentParams) {
        if (!this.activeSession) {
            throw new Error('No active session - create session first');
        }

        // 1. Show intent preview to user (frontend UX)
        const intent = this.buildIntent(intentParams);
        const approved = await this.showIntentPreview(intent);
        
        if (!approved) return { cancelled: true };

        // 2. Sign intent with session key (frontend)
        const signature = await this.signWithSession(intent);
        
        // 3. Start progress tracking (frontend UX)
        const progressTracker = this.startProgressTracking(intent.intent_id);
        
        // 4. Submit to backend for execution
        try {
            const result = await this.walletContract.execute_intent_with_session(
                this.activeSession,
                intent,
                'prediction-verifier.near' // verifier contract
            );
            
            progressTracker.complete(result);
            return result;
        } catch (error) {
            progressTracker.error(error);
            throw error;
        }
    }

    /**
     * Monitor cross-chain progress (frontend UX)
     */
    startProgressTracking(intentId) {
        const steps = [
            'Signature Verification',
            'Bridge Initiation', 
            'Confirmation Waiting',
            'Bridge Processing',
            'Settlement'
        ];

        let currentStep = 0;
        
        const progressInterval = setInterval(async () => {
            const progress = await this.walletContract.get_progress(intentId);
            
            if (progress) {
                this.updateProgressUI(progress);
                
                if (progress.completed_steps === progress.total_steps) {
                    clearInterval(progressInterval);
                    this.showSuccessMessage(progress);
                } else if (progress.current_step.startsWith('Failed')) {
                    clearInterval(progressInterval);
                    this.showErrorMessage(progress);
                }
            }
        }, 2000); // Poll every 2 seconds

        return {
            complete: (result) => {
                clearInterval(progressInterval);
                this.showSuccessMessage(result);
            },
            error: (error) => {
                clearInterval(progressInterval);
                this.showErrorMessage(error);
            }
        };
    }

    /**
     * Frontend session key management
     */
    async generateSessionKey() {
        const keyPair = nacl.sign.keyPair();
        return {
            publicKey: Buffer.from(keyPair.publicKey).toString('hex'),
            secretKey: Buffer.from(keyPair.secretKey).toString('hex')
        };
    }

    async signWithSession(intent) {
        const sessionKey = this.sessionKeys.get(this.activeSession);
        if (!sessionKey) throw new Error('Session key not found');
        
        const message = JSON.stringify(intent);
        const signature = nacl.sign(
            Buffer.from(message),
            Buffer.from(sessionKey.secretKey, 'hex')
        );
        
        return Buffer.from(signature).toString('hex');
    }

    /**
     * UX Methods - Frontend handles all user interactions
     */
    async showIntentPreview(intent) {
        return new Promise((resolve) => {
            const modal = document.createElement('div');
            modal.innerHTML = `
                <div class="intent-preview">
                    <h3>🎯 Cross-Chain Intent</h3>
                    <p><strong>Action:</strong> ${intent.intent_type}</p>
                    <p><strong>Amount:</strong> ${intent.amount / 1_000_000} USDC</p>
                    <p><strong>Market:</strong> ${intent.market_id}</p>
                    <p><strong>Source Chain:</strong> ${this.getChainName(intent.cross_chain?.source_chain_id)}</p>
                    <button onclick="resolve(true)">✅ Approve</button>
                    <button onclick="resolve(false)">❌ Cancel</button>
                </div>
            `;
            
            document.body.appendChild(modal);
            
            // In real implementation, this would be a proper modal
            setTimeout(() => resolve(true), 1000); // Auto-approve for demo
        });
    }

    updateProgressUI(progress) {
        const progressBar = document.getElementById('cross-chain-progress');
        if (progressBar) {
            const percentage = (progress.completed_steps / progress.total_steps) * 100;
            progressBar.style.width = `${percentage}%`;
            progressBar.innerHTML = `${progress.current_step} (${progress.completed_steps}/${progress.total_steps})`;
        }
        
        console.log(`📊 Progress: ${progress.current_step} (${progress.completed_steps}/${progress.total_steps})`);
    }

    buildIntent(params) {
        return {
            intent_id: `intent_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`,
            user: this.account.accountId,
            market_id: params.marketId,
            intent_type: params.intentType,
            outcome: params.outcome,
            amount: params.amount,
            deadline: Date.now() * 1_000_000 + 3600 * 1_000_000_000, // 1 hour
            order_type: params.orderType || 'Market',
            cross_chain: params.crossChain ? {
                source_chain_id: params.crossChain.chainId,
                source_user: params.crossChain.userAddress,
                source_token: params.crossChain.tokenAddress,
                bridge_min_amount: params.amount,
                return_to_source: params.crossChain.returnToSource || false
            } : null
        };
    }

    getChainName(chainId) {
        const chains = {
            1: 'Ethereum',
            137: 'Polygon', 
            42161: 'Arbitrum',
            10: 'Optimism',
            8453: 'Base'
        };
        return chains[chainId] || `Chain ${chainId}`;
    }
}

/**
 * Example Usage
 */
async function initSmartWallet() {
    const config = {
        networkId: 'mainnet',
        nodeUrl: 'https://rpc.mainnet.near.org'
    };
    
    const smartWallet = new SmartWalletSDK(config, 'smart-wallet.prediction-market.near');
    
    // 1. Link Ethereum account (one-time)
    await smartWallet.linkCrossChainAccount(
        '0x742d35cc6e8a00dc72b0a9e4a8c52a25c8c12345',
        1 // Ethereum
    );
    
    // 2. Create session with permissions
    await smartWallet.createSession({
        max_amount_per_intent: 100_000_000, // 100 USDC
        max_total_amount: 1_000_000_000,    // 1000 USDC  
        allowed_markets: [],                 // All markets
        gasless_enabled: true
    });
    
    // 3. Execute cross-chain intent (one click!)
    const result = await smartWallet.executeCrossChainIntent({
        marketId: 'btc_100k_2025',
        intentType: 'BuyShares',
        outcome: 1, // YES
        amount: 50_000_000, // 50 USDC
        crossChain: {
            chainId: 1,
            userAddress: '0x742d35cc...',
            tokenAddress: '0xa0b86a33...', // USDC
            returnToSource: true
        }
    });
    
    console.log('✅ Cross-chain intent executed:', result);
}

export { SmartWalletSDK };