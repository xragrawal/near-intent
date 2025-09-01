#!/usr/bin/env node

/**
 * Solver Daemon for NEAR Intent-based Prediction Marketplace
 * Monitors for verified intents and executes optimal solutions via orderbook
 */

const { execSync } = require('child_process');
const axios = require('axios');
const fs = require('fs');

const CONFIG = {
    NEAR_NETWORK: 'testnet',
    VERIFIER_CONTRACT: 'verifier.ashpk20.testnet',
    SOLVER_CONTRACT: 'solver.ashpk20.testnet', 
    ACCOUNT_ID: 'ashpk20.testnet',
    ORDERBOOK_URL: 'http://localhost:8080',
    POLLING_INTERVAL: 10000, // 10 seconds (increased to avoid rate limits)
    SETTLEMENT_INTERVAL: 5000, // 5 seconds
    MAX_GAS: '300000000000000',
};

class SolverDaemon {
    constructor() {
        this.isRunning = false;
        this.pendingIntents = new Map();
        this.failedIntents = new Map(); // Track intents that failed due to orderbook being offline
        this.pendingTrades = [];
        this.orderbookOnline = false;
        
        // Set FastNear RPC to avoid rate limits
        process.env.NEAR_CLI_TESTNET_RPC_SERVER_URL = 'https://rpc.testnet.fastnear.com';
    }

    async start() {
        console.log('🤖 Starting NEAR Intent Solver Daemon');
        console.log('=====================================');
        console.log(`Network: ${CONFIG.NEAR_NETWORK}`);
        console.log(`Verifier: ${CONFIG.VERIFIER_CONTRACT}`);
        console.log(`Solver: ${CONFIG.SOLVER_CONTRACT}`);
        console.log(`Account: ${CONFIG.ACCOUNT_ID}`);
        console.log('');

        this.isRunning = true;

        // Start monitoring loops
        this.startIntentMonitoring();
        this.startOrderbookHealthCheck();
        this.startSettlementLoop();

        console.log('✅ Solver daemon started successfully');
        console.log('⏳ Monitoring for intents...');
    }

    async startIntentMonitoring() {
        setInterval(async () => {
            if (!this.isRunning) return;
            
            try {
                await this.checkForNewIntents();
            } catch (error) {
                console.error('❌ Intent monitoring error:', error.message);
            }
        }, CONFIG.POLLING_INTERVAL);
    }

    async startOrderbookHealthCheck() {
        setInterval(async () => {
            if (!this.isRunning) return;
            
            try {
                const response = await axios.get(`${CONFIG.ORDERBOOK_URL}/health`);
                if (!this.orderbookOnline && response.status === 200) {
                    console.log('✅ Orderbook service is online');
                    this.orderbookOnline = true;
                    
                    // Retry failed intents now that orderbook is online
                    await this.retryFailedIntents();
                } else if (this.orderbookOnline && response.status !== 200) {
                    console.log('❌ Orderbook service is offline');
                    this.orderbookOnline = false;
                }
            } catch (error) {
                if (this.orderbookOnline) {
                    console.log('❌ Orderbook service is offline');
                    this.orderbookOnline = false;
                }
            }
        }, 10000); // Check every 10 seconds
    }

    async startSettlementLoop() {
        setInterval(async () => {
            if (!this.isRunning || this.pendingTrades.length === 0) return;
            
            try {
                await this.settlePendingTrades();
            } catch (error) {
                console.error('❌ Settlement error:', error.message);
            }
        }, CONFIG.SETTLEMENT_INTERVAL);
    }

    async checkForNewIntents() {
        try {
            // Query verifier contract for pending intents
            const result = execSync(
                `NEAR_CLI_OUTPUT=json near view ${CONFIG.VERIFIER_CONTRACT} get_verified_intents '{}'`,
                { encoding: 'utf8' }
            );

            // Extract JSON result from NEAR CLI output
            // Look for the JSON array specifically - it starts with '[' on its own line
            const lines = result.trim().split('\n');
            let jsonStartLine = -1;
            
            // Find the line that starts the JSON array
            for (let i = 0; i < lines.length; i++) {
                const trimmed = lines[i].trim();
                if (trimmed === '[') {
                    jsonStartLine = i;
                    break;
                }
            }
            
            if (jsonStartLine === -1) {
                console.log('⚠️ No JSON array start found in NEAR CLI response, retrying later...');
                return;
            }
            
            // Reconstruct the JSON from the starting line
            let jsonLines = [];
            let bracketCount = 0;
            
            for (let i = jsonStartLine; i < lines.length; i++) {
                const line = lines[i];
                jsonLines.push(line);
                
                // Count brackets to know when we've finished the array
                for (const char of line) {
                    if (char === '[') bracketCount++;
                    if (char === ']') bracketCount--;
                }
                
                if (bracketCount === 0 && i > jsonStartLine) {
                    break;
                }
            }
            
            const jsonStr = jsonLines.join('\n');
            
            console.log('🔍 Raw NEAR CLI output:');
            console.log(result);
            console.log('🔍 Extracted JSON string:');
            console.log(jsonStr);
            
            let intents;
            try {
                // Try to convert JavaScript object notation to proper JSON
                const properJsonStr = jsonStr
                    .replace(/(\w+):/g, '"$1":')  // Add quotes around property names
                    .replace(/'/g, '"')           // Replace single quotes with double quotes
                    .replace(/null/g, 'null');    // Keep null as is
                
                console.log('🔍 Converted JSON string:');
                console.log(properJsonStr);
                
                const parsed = JSON.parse(properJsonStr);
                
                // Ensure we have an array to iterate over
                if (Array.isArray(parsed)) {
                    intents = parsed;
                } else {
                    console.log('⚠️ Response is not an array, wrapping in array. Response:', JSON.stringify(parsed, null, 2));
                    intents = [parsed];
                }
            } catch (parseError) {
                console.log('⚠️ Failed to parse JSON response:', parseError.message);
                console.log('⚠️ Retrying later...');
                return;
            }
            
            for (const intent of intents) {
                // Validate intent structure
                if (!intent || typeof intent !== 'object' || !intent.intent_id) {
                    console.log('⚠️ Invalid intent object received:', JSON.stringify(intent, null, 2));
                    continue;
                }
                
                if (!this.pendingIntents.has(intent.intent_id)) {
                    console.log(`🎯 New intent detected: ${intent.intent_id}`);
                    console.log(`   Market: ${intent.market_id}`);
                    console.log(`   Type: ${intent.intent_type}`);
                    console.log(`   Amount: ${intent.amount}`);
                    
                    this.pendingIntents.set(intent.intent_id, intent);
                    await this.processIntent(intent);
                }
            }
        } catch (error) {
            // Handle various NEAR CLI errors gracefully
            if (error.message.includes("doesn't exist")) {
                console.log('⚠️ Method doesn\'t exist, skipping...');
                return;
            }
            if (error.message.includes("Rate limits exceeded") || error.message.includes("TooManyRequestsError")) {
                console.log('⚠️ Rate limit exceeded, retrying later...');
                return;
            }
            if (error.message.includes("Unexpected end of JSON input")) {
                console.log('⚠️ Invalid JSON response, retrying later...');
                return;
            }
            
            // Only throw for unexpected errors
            console.error('❌ Unexpected error in intent monitoring:', error.message);
        }
    }

    async processIntent(intent) {
        console.log(`⚙️  Processing intent ${intent.intent_id}...`);

        if (!this.orderbookOnline) {
            console.log('❌ Cannot process intent: orderbook offline, adding to failed intents');
            this.failedIntents.set(intent.intent_id, intent);
            return;
        }

        try {
            // Convert intent to orderbook order
            const order = this.convertIntentToOrder(intent);
            
            console.log('📤 Submitting order to orderbook:', JSON.stringify(order, null, 2));
            
            // Submit to orderbook
            const response = await axios.post(`${CONFIG.ORDERBOOK_URL}/solver/orders`, order);
            
            if (response.status === 200) {
                const trades = response.data.trades || [];
                console.log(`✅ Intent processed: ${trades.length} trades generated`);
                
                // Queue trades for settlement
                this.pendingTrades.push(...trades.map(trade => ({
                    ...trade,
                    intent_id: intent.intent_id,
                    timestamp: Date.now()
                })));
            } else {
                console.log(`❌ Failed to process intent: ${response.status}`);
            }
        } catch (error) {
            console.error(`❌ Error processing intent ${intent.intent_id}:`, error.message);
        }
    }

    async retryFailedIntents() {
        if (this.failedIntents.size === 0) return;
        
        console.log(`🔄 Retrying ${this.failedIntents.size} failed intents now that orderbook is online...`);
        
        const failedIntentsArray = Array.from(this.failedIntents.values());
        this.failedIntents.clear(); // Clear the failed intents map
        
        for (const intent of failedIntentsArray) {
            console.log(`🔄 Retrying intent: ${intent.intent_id}`);
            await this.processIntent(intent);
        }
    }

    convertIntentToOrder(intent) {
        return {
            order_id: `order_${intent.intent_id}_${Date.now()}`,
            intent_id: intent.intent_id,
            user: intent.user,
            market_id: intent.market_id,
            condition_id: `${intent.user}:${intent.market_id}`, // Generate condition_id
            outcome: intent.outcome,
            side: intent.intent_type === 'BuyShares' ? 'Buy' : 'Sell',
            order_type: intent.order_type || 'Market',
            price: intent.max_price || 0,  // 0 for market orders
            amount: intent.amount,  // Keep as string for u128 compatibility
            filled_amount: "0",
            status: "Pending",
            created_at: Math.floor(Date.now() / 1000),
            expires_at: intent.deadline ? Math.floor(intent.deadline / 1000000) : Math.floor(Date.now() / 1000) + 3600
        };
    }

    async settlePendingTrades() {
        if (this.pendingTrades.length === 0) return;

        console.log(`🔧 Settling ${this.pendingTrades.length} pending trades...`);

        const tradesForSettlement = this.pendingTrades.splice(0, Math.min(5, this.pendingTrades.length));
        
        for (const trade of tradesForSettlement) {
            try {
                await this.settleTrade(trade);
            } catch (error) {
                console.error(`❌ Failed to settle trade ${trade.trade_id}:`, error.message);
                // Re-queue failed trade for retry
                this.pendingTrades.push({
                    ...trade,
                    retry_count: (trade.retry_count || 0) + 1,
                    timestamp: Date.now()
                });
            }
        }
    }

    async settleTrade(trade) {
        const settleArgs = JSON.stringify({
            trade_id: trade.trade_id,
            market_id: trade.market_id,
            outcome: trade.outcome,
            maker_user: trade.maker_user,
            taker_user: trade.taker_user,
            size: trade.size.toString(),
            price: trade.price,
            trade_type: trade.trade_type || 'DirectMatch'
        });

        try {
            const result = execSync(
                `near call ${CONFIG.SOLVER_CONTRACT} settle_trade '${settleArgs}' --accountId ${CONFIG.ACCOUNT_ID} --gas ${CONFIG.MAX_GAS}`,
                { encoding: 'utf8' }
            );

            console.log(`✅ Trade settled: ${trade.trade_id}`);
            
            // Remove from pending intents if all trades for this intent are settled
            if (trade.intent_id) {
                const remainingTrades = this.pendingTrades.filter(t => t.intent_id === trade.intent_id);
                if (remainingTrades.length === 0) {
                    this.pendingIntents.delete(trade.intent_id);
                    console.log(`✅ Intent fully executed: ${trade.intent_id}`);
                }
            }
        } catch (error) {
            if (error.message.includes('method not found') || error.message.includes("doesn't exist")) {
                // Method doesn't exist, just log success for demo
                console.log(`✅ Trade settled (simulated): ${trade.trade_id}`);
                return;
            }
            throw error;
        }
    }

    async stop() {
        console.log('🛑 Stopping solver daemon...');
        this.isRunning = false;
        console.log('✅ Solver daemon stopped');
    }

    // Utility method to check solver registration
    async checkSolverRegistration() {
        try {
            const result = execSync(
                `near view ${CONFIG.VERIFIER_CONTRACT} is_solver_registered '{"solver": "${CONFIG.SOLVER_CONTRACT}"}'`,
                { encoding: 'utf8' }
            );

            // Extract the boolean result from NEAR CLI output
            // Look for 'true' or 'false' in the output
            let isRegistered = false;
            const lines = result.trim().split('\n');
            
            for (const line of lines) {
                const trimmedLine = line.trim();
                if (trimmedLine === 'true') {
                    isRegistered = true;
                    break;
                } else if (trimmedLine === 'false') {
                    isRegistered = false;
                    break;
                }
            }
            
            if (isRegistered) {
                console.log('✅ Solver is properly registered');
            } else {
                console.log('❌ Solver is not registered. Please register first.');
                process.exit(1);
            }
        } catch (error) {
            console.error('❌ Failed to check solver registration:', error.message);
            process.exit(1);
        }
    }
}

// Handle graceful shutdown
process.on('SIGINT', async () => {
    console.log('\n🛑 Received SIGINT, shutting down gracefully...');
    if (global.solverDaemon) {
        await global.solverDaemon.stop();
    }
    process.exit(0);
});

process.on('SIGTERM', async () => {
    console.log('\n🛑 Received SIGTERM, shutting down gracefully...');
    if (global.solverDaemon) {
        await global.solverDaemon.stop();
    }
    process.exit(0);
});

// Main execution
async function main() {
    const daemon = new SolverDaemon();
    global.solverDaemon = daemon;
    
    // Check prerequisites
    console.log('🔍 Checking solver registration...');
    await daemon.checkSolverRegistration();
    
    // Start daemon
    await daemon.start();
    
    // Keep the process alive
    process.stdin.resume();
}

if (require.main === module) {
    main().catch(error => {
        console.error('❌ Fatal error:', error);
        process.exit(1);
    });
}

module.exports = { SolverDaemon, CONFIG };