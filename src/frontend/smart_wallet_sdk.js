/**
 * 🎯 Smart Wallet Frontend SDK - Workshop-Aligned Hybrid Architecture
 * 
 * This SDK acts as the "User's Agent" handling UX, key management, and orchestration
 * while the backend contract provides security validation and state persistence.
 * 
 * Perfect alignment with NEAR Intent Workshop patterns:
 * - Frontend: Session keys, UX, orchestration  
 * - Backend: Security validation, state management
 * - User Experience: One-click cross-chain intents
 */

import { Near, Account, Contract, keyStores, utils } from 'near-api-js';
import { Buffer } from 'buffer';

class SmartWalletSDK {
    constructor(nearConfig, contracts) {
        this.near = new Near(nearConfig);
        this.account = null;
        this.contracts = contracts; // { smartWallet, verifier, solver }
        
        // Frontend session management
        this.sessionKeys = new Map();
        this.activeSession = null;
        this.progressCallbacks = new Map();
        
        // UX state
        this.isInitialized = false;
        this.crossChainAccounts = new Map();
        
        console.log('🚀 Smart Wallet SDK initialized (Workshop Hybrid Architecture)');
    }

    /**
     * Initialize SDK with user account
     */
    async initialize(accountId) {
        this.account = new Account(this.near.connection, accountId);
        
        // Initialize contracts
        this.smartWalletContract = new Contract(
            this.account,
            this.contracts.smartWallet,
            {
                viewMethods: ['get_session', 'get_cross_chain_account', 'get_daily_limit'],
                changeMethods: ['link_cross_chain_account', 'create_session', 'execute_intent_with_session', 'batch_execute_intents']
            }
        );
        
        this.isInitialized = true;
        console.log(`✅ Smart Wallet SDK ready for account: ${accountId}`);
        
        return this;
    }

    /**
     * 🔗 Link Cross-Chain Account (One-time setup)
     * Frontend generates signature, backend validates and stores
     */
    async linkCrossChainAccount(sourceAddress, chainId, privateKey) {
        if (!this.isInitialized) throw new Error('SDK not initialized');
        
        console.log(`🔗 Linking ${sourceAddress} on chain ${chainId}...`);
        
        try {
            // 1. Generate signature proof (Frontend)
            const message = `Link ${sourceAddress} on chain ${chainId} to ${this.account.accountId}`;
            const signature = await this.generateEVMSignature(message, privateKey);
            
            // 2. Submit to backend contract
            const result = await this.smartWalletContract.link_cross_chain_account({
                source_address: sourceAddress,
                source_chain_id: chainId,
                signature: signature
            });
            
            // 3. Cache locally for UX
            this.crossChainAccounts.set(sourceAddress, {
                chainId,
                nearAccount: result,
                linkedAt: Date.now()
            });
            
            console.log(`✅ Linked ${sourceAddress} -> ${result}`);
            this.showNotification(`🔗 Cross-chain account linked successfully!`, 'success');
            
            return result;
        } catch (error) {
            console.error('❌ Failed to link cross-chain account:', error);
            this.showNotification(`❌ Failed to link account: ${error.message}`, 'error');
            throw error;
        }
    }

    /**
     * 🔑 Create Session for Gasless Transactions
     * Frontend generates session key, backend validates permissions
     */
    async createSession(permissions, durationHours = 1) {
        if (!this.isInitialized) throw new Error('SDK not initialized');
        
        console.log(`🔑 Creating session with permissions:`, permissions);
        
        try {
            // 1. Generate session key pair (Frontend)
            const sessionKeyPair = await this.generateSessionKeyPair();
            
            // 2. Create session on backend
            const sessionId = await this.smartWalletContract.create_session({
                user_account: this.account.accountId,
                session_public_key: sessionKeyPair.publicKey,
                permissions: permissions,
                duration_override: durationHours * 3600 * 1_000_000_000 // Convert to nanoseconds
            });
            
            // 3. Store session key locally (Frontend)
            this.sessionKeys.set(sessionId, sessionKeyPair.secretKey);
            this.activeSession = sessionId;
            
            console.log(`✅ Session created: ${sessionId}`);
            this.showNotification(`🔑 Session created! Gasless transactions enabled.`, 'success');
            
            return sessionId;
        } catch (error) {
            console.error('❌ Failed to create session:', error);
            this.showNotification(`❌ Session creation failed: ${error.message}`, 'error');
            throw error;
        }
    }

    /**
     * 🎯 Execute Cross-Chain Intent (One-Click UX!)
     * This is the main UX - user expresses their goal, system handles complexity
     */
    async executeCrossChainIntent(intentParams, options = {}) {
        if (!this.activeSession) {
            throw new Error('No active session - please create session first');
        }
        
        console.log('🎯 Executing cross-chain intent:', intentParams);
        
        try {
            // 1. Build intent object (Frontend)
            const intent = this.buildIntent(intentParams);
            
            // 2. Show intent preview to user (Frontend UX)
            const userApproved = await this.showIntentPreview(intent, options);
            if (!userApproved) {
                return { cancelled: true, reason: 'User cancelled' };
            }
            
            // 3. Sign intent with session key (Frontend)
            const sessionSignature = await this.signWithSessionKey(intent);
            
            // 4. Start progress tracking (Frontend UX)
            const progressTracker = this.startProgressTracking(intent.intent_id, intentParams);
            
            // 5. Submit to backend smart wallet
            const executionPromise = this.smartWalletContract.execute_intent_with_session({
                session_id: this.activeSession,
                intent: intent,
                session_signature: sessionSignature
            });
            
            // 6. Handle result with progress updates
            const result = await this.handleExecutionWithProgress(executionPromise, progressTracker);
            
            console.log('✅ Cross-chain intent completed:', result);
            return result;
            
        } catch (error) {
            console.error('❌ Cross-chain intent failed:', error);
            this.showNotification(`❌ Transaction failed: ${error.message}`, 'error');
            throw error;
        }
    }

    /**
     * 📦 Batch Execute Multiple Intents
     * Frontend can batch multiple operations for better UX
     */
    async batchExecuteIntents(intentParamsList, options = {}) {
        if (!this.activeSession) {
            throw new Error('No active session available');
        }
        
        if (intentParamsList.length > 5) {
            throw new Error('Maximum 5 intents per batch');
        }
        
        console.log(`📦 Batching ${intentParamsList.length} intents...`);
        
        try {
            // 1. Build and sign all intents
            const intentsWithSignatures = [];
            for (const params of intentParamsList) {
                const intent = this.buildIntent(params);
                const signature = await this.signWithSessionKey(intent);
                intentsWithSignatures.push([intent, signature]);
            }
            
            // 2. Show batch preview
            const approved = await this.showBatchPreview(intentsWithSignatures, options);
            if (!approved) return { cancelled: true };
            
            // 3. Execute batch
            const result = await this.smartWalletContract.batch_execute_intents({
                session_id: this.activeSession,
                intents_with_signatures: intentsWithSignatures
            });
            
            console.log('✅ Batch execution completed:', result);
            this.showNotification(`📦 Batch of ${intentParamsList.length} intents executed!`, 'success');
            
            return result;
            
        } catch (error) {
            console.error('❌ Batch execution failed:', error);
            this.showNotification(`❌ Batch failed: ${error.message}`, 'error');
            throw error;
        }
    }

    /**
     * 📊 Real-time Progress Tracking (Frontend UX)
     * Shows user exactly what's happening during cross-chain operations
     */
    startProgressTracking(intentId, intentParams) {
        const steps = [
            { name: 'Signature Verification', description: 'Verifying cross-chain signatures' },
            { name: 'Bridge Initiation', description: 'Starting bridge transaction' },
            { name: 'Confirmation Waiting', description: 'Waiting for blockchain confirmations' },
            { name: 'Bridge Processing', description: 'Processing through NEAR Bridge' },
            { name: 'Settlement', description: 'Completing prediction market trade' }
        ];
        
        let currentStep = 0;
        const startTime = Date.now();
        
        // Create progress UI
        this.showProgressModal(intentId, steps, intentParams);
        
        // Poll for progress updates
        const progressInterval = setInterval(async () => {
            try {
                // In production, this would query the monitor contract
                // For demo, simulate progress
                if (currentStep < steps.length) {
                    this.updateProgressUI(intentId, currentStep, steps);
                    currentStep++;
                } else {
                    clearInterval(progressInterval);
                    this.completeProgressTracking(intentId, Date.now() - startTime);
                }
            } catch (error) {
                clearInterval(progressInterval);
                this.handleProgressError(intentId, error);
            }
        }, 3000); // Update every 3 seconds
        
        return {
            complete: () => {
                clearInterval(progressInterval);
                this.completeProgressTracking(intentId, Date.now() - startTime);
            },
            error: (error) => {
                clearInterval(progressInterval);
                this.handleProgressError(intentId, error);
            }
        };
    }

    /**
     * 🔐 Session Key Management (Frontend)
     */
    async generateSessionKeyPair() {
        // Generate ed25519 key pair for session
        const keyPair = utils.KeyPair.fromRandom('ed25519');
        return {
            publicKey: keyPair.getPublicKey().toString(),
            secretKey: keyPair.toString()
        };
    }

    async signWithSessionKey(intent) {
        const sessionKey = this.sessionKeys.get(this.activeSession);
        if (!sessionKey) throw new Error('Session key not found');
        
        // Create signature of intent
        const message = JSON.stringify(intent);
        const keyPair = utils.KeyPair.fromString(sessionKey);
        const signature = keyPair.sign(Buffer.from(message));
        
        return Buffer.from(signature.signature).toString('base64');
    }

    /**
     * 🏗️ Intent Builder (Frontend)
     */
    buildIntent(params) {
        const intent = {
            intent_id: `intent_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`,
            user: this.account.accountId,
            market_id: params.marketId,
            intent_type: params.intentType,
            outcome: params.outcome,
            amount: utils.format.parseNearAmount(params.amount.toString()).toString(),
            max_price: params.maxPrice,
            min_price: params.minPrice,
            deadline: (Date.now() + 3600000) * 1_000_000, // 1 hour from now in nanoseconds
            order_type: params.orderType || 'Market',
            cross_chain: params.crossChain ? {
                source_chain_id: params.crossChain.chainId,
                source_user: params.crossChain.userAddress,
                source_token: params.crossChain.tokenAddress,
                bridge_min_amount: utils.format.parseNearAmount(params.crossChain.minAmount?.toString() || '5').toString(),
                return_to_source: params.crossChain.returnToSource || false
            } : null
        };
        
        return intent;
    }

    /**
     * 🎨 UX Methods - Frontend handles all user interactions
     */
    async showIntentPreview(intent, options = {}) {
        return new Promise((resolve) => {
            const modal = this.createModal('intent-preview', `
                <div class="intent-preview">
                    <h3>🎯 Cross-Chain Intent Preview</h3>
                    <div class="intent-details">
                        <p><strong>Action:</strong> ${intent.intent_type}</p>
                        <p><strong>Market:</strong> ${intent.market_id}</p>
                        <p><strong>Outcome:</strong> ${intent.outcome === 1 ? 'YES' : 'NO'}</p>
                        <p><strong>Amount:</strong> ${utils.format.formatNearAmount(intent.amount)} USDC</p>
                        ${intent.cross_chain ? `
                            <p><strong>Source Chain:</strong> ${this.getChainName(intent.cross_chain.source_chain_id)}</p>
                            <p><strong>Return to Source:</strong> ${intent.cross_chain.return_to_source ? 'Yes' : 'No'}</p>
                        ` : ''}
                    </div>
                    <div class="intent-actions">
                        <button class="btn-approve" onclick="window.approveIntent()">✅ Execute Intent</button>
                        <button class="btn-cancel" onclick="window.cancelIntent()">❌ Cancel</button>
                    </div>
                </div>
            `);
            
            // Set up approval handlers
            window.approveIntent = () => {
                document.body.removeChild(modal);
                delete window.approveIntent;
                delete window.cancelIntent;
                resolve(true);
            };
            
            window.cancelIntent = () => {
                document.body.removeChild(modal);
                delete window.approveIntent; 
                delete window.cancelIntent;
                resolve(false);
            };
        });
    }

    showProgressModal(intentId, steps, params) {
        const modal = this.createModal('progress-modal', `
            <div class="progress-modal">
                <h3>🔄 Cross-Chain Transaction Progress</h3>
                <p>Processing your ${params.intentType} for ${params.amount} USDC...</p>
                
                <div class="progress-steps" id="progress-steps-${intentId}">
                    ${steps.map((step, i) => `
                        <div class="progress-step" data-step="${i}">
                            <div class="step-indicator">⏳</div>
                            <div class="step-content">
                                <div class="step-name">${step.name}</div>
                                <div class="step-description">${step.description}</div>
                            </div>
                        </div>
                    `).join('')}
                </div>
                
                <div class="progress-bar">
                    <div class="progress-fill" id="progress-fill-${intentId}" style="width: 0%"></div>
                </div>
                
                <div class="progress-info">
                    <span id="progress-text-${intentId}">Starting transaction...</span>
                </div>
            </div>
        `);
        
        this.progressCallbacks.set(intentId, modal);
    }

    updateProgressUI(intentId, currentStep, steps) {
        const modal = this.progressCallbacks.get(intentId);
        if (!modal) return;
        
        const progressPercent = ((currentStep + 1) / steps.length) * 100;
        
        // Update progress bar
        const progressFill = modal.querySelector(`#progress-fill-${intentId}`);
        if (progressFill) {
            progressFill.style.width = `${progressPercent}%`;
        }
        
        // Update current step
        const progressText = modal.querySelector(`#progress-text-${intentId}`);
        if (progressText) {
            progressText.textContent = `${steps[currentStep]?.name || 'Processing'}...`;
        }
        
        // Update step indicators
        const stepElements = modal.querySelectorAll('.progress-step');
        stepElements.forEach((elem, i) => {
            const indicator = elem.querySelector('.step-indicator');
            if (i < currentStep) {
                indicator.textContent = '✅';
                elem.classList.add('completed');
            } else if (i === currentStep) {
                indicator.textContent = '🔄';
                elem.classList.add('active');
            }
        });
        
        console.log(`📊 Progress: ${currentStep + 1}/${steps.length} - ${steps[currentStep]?.name}`);
    }

    completeProgressTracking(intentId, duration) {
        const modal = this.progressCallbacks.get(intentId);
        if (modal) {
            modal.innerHTML = `
                <div class="success-modal">
                    <h3>✅ Transaction Complete!</h3>
                    <p>Your cross-chain intent was executed successfully.</p>
                    <p><small>Completed in ${Math.round(duration / 1000)} seconds</small></p>
                    <button onclick="this.closest('.modal').remove()">Close</button>
                </div>
            `;
            
            setTimeout(() => {
                if (modal.parentNode) modal.remove();
            }, 5000); // Auto-close after 5 seconds
        }
        
        this.progressCallbacks.delete(intentId);
        this.showNotification('🎉 Cross-chain intent completed successfully!', 'success');
    }

    /**
     * 🛠️ Utility Methods
     */
    createModal(className, content) {
        const modal = document.createElement('div');
        modal.className = `modal ${className}`;
        modal.innerHTML = content;
        modal.style.cssText = `
            position: fixed; top: 50%; left: 50%; 
            transform: translate(-50%, -50%);
            background: white; padding: 20px; 
            border-radius: 12px; box-shadow: 0 8px 32px rgba(0,0,0,0.3);
            z-index: 10000; min-width: 400px;
            font-family: system-ui, sans-serif;
        `;
        
        document.body.appendChild(modal);
        return modal;
    }

    showNotification(message, type = 'info') {
        const notification = document.createElement('div');
        notification.style.cssText = `
            position: fixed; top: 20px; right: 20px;
            padding: 12px 20px; border-radius: 8px;
            color: white; font-weight: 500; z-index: 10001;
            background: ${type === 'success' ? '#22c55e' : type === 'error' ? '#ef4444' : '#3b82f6'};
        `;
        notification.textContent = message;
        
        document.body.appendChild(notification);
        setTimeout(() => notification.remove(), 4000);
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

    async generateEVMSignature(message, privateKey) {
        // In production, use proper EVM signature generation
        // For demo, return mock signature
        return `0x${'a'.repeat(128)}01`;
    }

    // Session and account management
    getActiveSession() { return this.activeSession; }
    getCrossChainAccounts() { return Array.from(this.crossChainAccounts.entries()); }
    isSessionActive() { return !!this.activeSession; }
}

/**
 * 🚀 Example Usage - Workshop-Perfect UX
 */
const ExampleUsage = {
    async initializeSmartWallet() {
        // 1. Initialize SDK
        const sdk = new SmartWalletSDK(
            {
                networkId: 'testnet',
                nodeUrl: 'https://rpc.testnet.near.org'
            },
            {
                smartWallet: 'smart-wallet.prediction-market.testnet',
                verifier: 'verifier.prediction-market.testnet', 
                solver: 'solver.prediction-market.testnet'
            }
        );
        
        await sdk.initialize('alice.testnet');
        
        // 2. Link cross-chain account (one-time)
        await sdk.linkCrossChainAccount(
            '0x742d35cc6e8a00dc72b0a9e4a8c52a25c8c12345',
            1, // Ethereum
            'private_key_here' // In production, get from wallet
        );
        
        // 3. Create session with permissions
        await sdk.createSession({
            max_amount_per_intent: utils.format.parseNearAmount('100'), // 100 USDC
            max_total_amount: utils.format.parseNearAmount('1000'),     // 1000 USDC
            allowed_markets: [], // All markets allowed
            allowed_intent_types: ['BuyShares', 'SellShares'],
            gasless_enabled: true
        });
        
        // 4. Execute cross-chain intent (ONE CLICK!)
        const result = await sdk.executeCrossChainIntent({
            marketId: 'btc_100k_2025',
            intentType: 'BuyShares',
            outcome: 1, // YES
            amount: 50, // 50 USDC
            crossChain: {
                chainId: 1, // Ethereum
                userAddress: '0x742d35cc...',
                tokenAddress: '0xa0b86a33...', // USDC
                returnToSource: true
            }
        });
        
        console.log('🎉 Cross-chain intent completed!', result);
        return result;
    }
};

export { SmartWalletSDK, ExampleUsage };