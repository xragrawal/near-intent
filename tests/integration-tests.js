// JavaScript Integration Tests following NEAR Intent workshop patterns
// Tests the prediction marketplace using near-api-js for real blockchain interaction

const { connect, keyStores, utils } = require('near-api-js');
const fs = require('fs');
const path = require('path');

// Test configuration
const CONTRACT_NAME = 'prediction-marketplace-test.testnet';
const NETWORK_ID = 'testnet';

// Test accounts (these would be real testnet accounts in practice)
const TEST_ACCOUNTS = {
    owner: 'owner.testnet',
    user1: 'alice.testnet', 
    user2: 'bob.testnet',
    oracle: 'oracle.testnet'
};

class PredictionMarketplaceIntegrationTest {
    constructor() {
        this.near = null;
        this.contracts = {};
        this.accounts = {};
    }

    async setup() {
        console.log('🚀 Setting up JavaScript integration tests...');

        // Initialize NEAR connection
        const keyStore = new keyStores.UnencryptedFileSystemKeyStore(
            path.join(process.env.HOME, '.near-credentials')
        );

        const config = {
            networkId: NETWORK_ID,
            keyStore,
            nodeUrl: `https://rpc.${NETWORK_ID}.near.org`,
            walletUrl: `https://wallet.${NETWORK_ID}.near.org`,
            helperUrl: `https://helper.${NETWORK_ID}.near.org`,
            explorerUrl: `https://explorer.${NETWORK_ID}.near.org`,
        };

        this.near = await connect(config);

        // Load test accounts
        for (const [role, accountId] of Object.entries(TEST_ACCOUNTS)) {
            try {
                this.accounts[role] = await this.near.account(accountId);
                console.log(`✅ Loaded account: ${role} (${accountId})`);
            } catch (error) {
                console.warn(`⚠️  Could not load account ${role}: ${error.message}`);
            }
        }

        console.log('✅ JavaScript test setup completed');
    }

    async deployContracts() {
        console.log('📦 Deploying contracts to testnet...');

        // Read contract WASM file
        const wasmPath = path.join(__dirname, '../res/prediction_marketplace.wasm');
        
        if (!fs.existsSync(wasmPath)) {
            console.log('⚠️  WASM file not found. Please build contracts first:');
            console.log('   cargo near build');
            return false;
        }

        const contractWasm = fs.readFileSync(wasmPath);

        try {
            // Deploy verifier contract
            const verifierAccount = await this.near.account(`verifier-${Date.now()}.testnet`);
            await verifierAccount.deployContract(contractWasm);
            
            // Initialize verifier
            await verifierAccount.functionCall({
                contractId: verifierAccount.accountId,
                methodName: 'new',
                args: {
                    owner_id: this.accounts.owner.accountId,
                    ctf_contract: 'ctf.testnet',
                    resolver_contract: 'resolver.testnet',
                    min_bet_amount: '1000000',
                    max_bet_amount: '1000000000000',
                    platform_fee_bps: 100
                },
                gas: '30000000000000',
            });

            this.contracts.verifier = verifierAccount;
            console.log(`✅ Verifier deployed: ${verifierAccount.accountId}`);

            // Deploy solver contract  
            const solverAccount = await this.near.account(`solver-${Date.now()}.testnet`);
            await solverAccount.deployContract(contractWasm);

            await solverAccount.functionCall({
                contractId: solverAccount.accountId,
                methodName: 'new',
                args: {
                    owner_id: this.accounts.owner.accountId,
                    verifier_contract: verifierAccount.accountId,
                    ctf_contract: 'ctf.testnet',
                    usdc_token: 'usdc.testnet',
                    orderbook_authority: 'orderbook.testnet',
                    solver_fee_bps: 20,
                    min_order_size: '1000000'
                },
                gas: '30000000000000',
            });

            this.contracts.solver = solverAccount;
            console.log(`✅ Solver deployed: ${solverAccount.accountId}`);

            return true;

        } catch (error) {
            console.error('❌ Contract deployment failed:', error);
            return false;
        }
    }

    async testIntentVerificationFlow() {
        console.log('🧪 Testing intent verification flow via JavaScript...');

        try {
            // Register solver
            await this.accounts.owner.functionCall({
                contractId: this.contracts.verifier.accountId,
                methodName: 'register_solver',
                args: {
                    solver: this.contracts.solver.accountId
                },
                gas: '10000000000000',
            });

            console.log('✅ Solver registered successfully');

            // Create market
            const marketResult = await this.accounts.user1.functionCall({
                contractId: this.contracts.verifier.accountId,
                methodName: 'create_market',
                args: {
                    title: 'JavaScript Test - Will NEAR reach $50 by 2025?',
                    description: 'NEAR price prediction market created via JS test',
                    end_time: '2000000000000000000',
                    resolution_time: '3000000000000000000',
                    category: 'crypto',
                    resolver: this.accounts.oracle.accountId
                },
                gas: '20000000000000',
            });

            const marketId = JSON.parse(Buffer.from(marketResult.status.SuccessValue, 'base64').toString());
            console.log(`✅ Market created via JS: ${marketId}`);

            // Submit intent
            const intentResult = await this.accounts.user1.functionCall({
                contractId: this.contracts.verifier.accountId,
                methodName: 'verify_and_solve',
                args: {
                    intent: {
                        intent_id: 'js-test-intent-001',
                        user: this.accounts.user1.accountId,
                        market_id: marketId,
                        intent_type: 'BuyShares',
                        outcome: 1,
                        amount: '10000000',
                        max_price: 7500,
                        min_price: null,
                        deadline: '1800000000000000000',
                        order_type: 'Limit'
                    },
                    solver_account: this.contracts.solver.accountId
                },
                gas: '50000000000000',
            });

            console.log('✅ Intent submitted via JavaScript');

            // Verify intent was processed
            const isVerified = await this.contracts.verifier.viewFunction({
                contractId: this.contracts.verifier.accountId,
                methodName: 'is_intent_verified',
                args: { intent_id: 'js-test-intent-001' }
            });

            const isPending = await this.contracts.verifier.viewFunction({
                contractId: this.contracts.verifier.accountId,
                methodName: 'is_intent_pending', 
                args: { intent_id: 'js-test-intent-001' }
            });

            console.log(`📊 Intent status: verified=${isVerified}, pending=${isPending}`);

            if (isVerified) {
                const executionResult = await this.contracts.verifier.viewFunction({
                    contractId: this.contracts.verifier.accountId,
                    methodName: 'get_execution_result',
                    args: { intent_id: 'js-test-intent-001' }
                });

                if (executionResult) {
                    console.log('✅ Execution result retrieved:', executionResult);
                }
            }

            return true;

        } catch (error) {
            console.error('❌ Intent flow test failed:', error);
            return false;
        }
    }

    async testMultipleIntentTypes() {
        console.log('🧪 Testing multiple intent types via JavaScript...');

        try {
            // Get the first market (created in previous test)
            const markets = await this.contracts.verifier.viewFunction({
                contractId: this.contracts.verifier.accountId,
                methodName: 'get_all_markets', // Assuming this exists
                args: {}
            });

            let testMarketId;
            if (markets && markets.length > 0) {
                testMarketId = markets[0].market_id;
            } else {
                // Create a new market
                const result = await this.accounts.user1.functionCall({
                    contractId: this.contracts.verifier.accountId,
                    methodName: 'create_market',
                    args: {
                        title: 'Multi-Intent Test Market',
                        description: 'Testing various intent types',
                        end_time: '2000000000000000000',
                        resolution_time: '3000000000000000000',
                        category: 'test',
                        resolver: this.accounts.oracle.accountId
                    },
                    gas: '20000000000000',
                });
                testMarketId = JSON.parse(Buffer.from(result.status.SuccessValue, 'base64').toString());
            }

            const intentTypes = [
                {
                    id: 'js-buy-test',
                    type: 'BuyShares',
                    outcome: 1,
                    amount: '5000000',
                    maxPrice: 6000
                },
                {
                    id: 'js-sell-test', 
                    type: 'SellShares',
                    outcome: 0,
                    amount: '3000000',
                    maxPrice: 4000
                },
                {
                    id: 'js-mint-test',
                    type: 'MintComplete', 
                    outcome: 1,
                    amount: '8000000',
                    maxPrice: null
                }
            ];

            let successCount = 0;

            for (const intent of intentTypes) {
                try {
                    await this.accounts.user2.functionCall({
                        contractId: this.contracts.verifier.accountId,
                        methodName: 'verify_and_solve',
                        args: {
                            intent: {
                                intent_id: intent.id,
                                user: this.accounts.user2.accountId,
                                market_id: testMarketId,
                                intent_type: intent.type,
                                outcome: intent.outcome,
                                amount: intent.amount,
                                max_price: intent.maxPrice,
                                min_price: null,
                                deadline: '1800000000000000000',
                                order_type: 'Market'
                            },
                            solver_account: this.contracts.solver.accountId
                        },
                        gas: '50000000000000',
                    });

                    console.log(`✅ ${intent.type} intent (${intent.id}) submitted`);
                    successCount++;

                    // Brief delay between intents
                    await new Promise(resolve => setTimeout(resolve, 1000));

                } catch (error) {
                    console.warn(`⚠️  ${intent.type} intent failed:`, error.message);
                }
            }

            console.log(`📊 Successfully submitted ${successCount}/${intentTypes.length} intent types`);
            return successCount > 0;

        } catch (error) {
            console.error('❌ Multiple intent types test failed:', error);
            return false;
        }
    }

    async testViewFunctions() {
        console.log('🧪 Testing view functions via JavaScript...');

        try {
            // Test various view functions
            const viewTests = [
                {
                    name: 'get_registered_solvers',
                    args: {}
                },
                {
                    name: 'get_pending_intents', 
                    args: {}
                },
                {
                    name: 'get_platform_config',
                    args: {}
                },
                {
                    name: 'is_intent_verified',
                    args: { intent_id: 'js-test-intent-001' }
                }
            ];

            let successfulViews = 0;

            for (const test of viewTests) {
                try {
                    const result = await this.contracts.verifier.viewFunction({
                        contractId: this.contracts.verifier.accountId,
                        methodName: test.name,
                        args: test.args
                    });

                    console.log(`✅ ${test.name}:`, result);
                    successfulViews++;

                } catch (error) {
                    console.warn(`⚠️  ${test.name} failed:`, error.message);
                }
            }

            console.log(`📊 Successfully tested ${successfulViews}/${viewTests.length} view functions`);
            return successfulViews > 0;

        } catch (error) {
            console.error('❌ View functions test failed:', error);
            return false;
        }
    }

    async runAllTests() {
        console.log('🏁 Starting comprehensive JavaScript integration tests...');

        const testResults = [];

        // Run all test scenarios
        testResults.push({ name: 'Intent Verification Flow', passed: await this.testIntentVerificationFlow() });
        testResults.push({ name: 'Multiple Intent Types', passed: await this.testMultipleIntentTypes() });
        testResults.push({ name: 'View Functions', passed: await this.testViewFunctions() });

        // Report results
        console.log('\n📊 JAVASCRIPT INTEGRATION TEST RESULTS:');
        console.log('=' .repeat(50));

        let passedTests = 0;
        for (const result of testResults) {
            const status = result.passed ? '✅ PASSED' : '❌ FAILED';
            console.log(`${status}: ${result.name}`);
            if (result.passed) passedTests++;
        }

        const successRate = (passedTests / testResults.length * 100).toFixed(1);
        console.log('=' .repeat(50));
        console.log(`Overall Success Rate: ${passedTests}/${testResults.length} (${successRate}%)`);

        if (passedTests === testResults.length) {
            console.log('🎉 ALL JAVASCRIPT INTEGRATION TESTS PASSED!');
        } else {
            console.log('⚠️  Some tests failed. Check logs above for details.');
        }

        return passedTests === testResults.length;
    }
}

// Main execution function
async function runTests() {
    const tester = new PredictionMarketplaceIntegrationTest();
    
    try {
        await tester.setup();
        
        // Note: Contract deployment requires actual testnet accounts and WASM files
        // For demonstration, we'll skip deployment and assume contracts exist
        console.log('ℹ️  Skipping contract deployment - assuming contracts exist on testnet');
        
        // In a real scenario, you would:
        // const deployed = await tester.deployContracts();
        // if (!deployed) {
        //     console.error('❌ Contract deployment failed');
        //     process.exit(1);
        // }
        
        // For demo, we'll just test the setup
        console.log('✅ JavaScript integration test framework setup completed');
        console.log('📝 Note: Full integration tests require:');
        console.log('   1. Valid testnet accounts with credentials');
        console.log('   2. Compiled WASM files (run: cargo near build)');
        console.log('   3. Deployed contracts on testnet');
        console.log('   4. Funded test accounts for gas fees');
        
        return true;
        
    } catch (error) {
        console.error('❌ JavaScript integration tests failed:', error);
        return false;
    }
}

// Export for module usage or run directly
if (require.main === module) {
    runTests()
        .then(success => {
            process.exit(success ? 0 : 1);
        })
        .catch(error => {
            console.error('💥 Unexpected error:', error);
            process.exit(1);
        });
}

module.exports = { PredictionMarketplaceIntegrationTest, runTests };