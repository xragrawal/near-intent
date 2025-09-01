#!/usr/bin/env node

/**
 * CTF Approval System Unit Test
 * Tests the ERC1155-style approval functionality
 */

const { execSync } = require('child_process');

const CONFIG = {
    network: 'testnet',
    ctf_contract: 'ctf2.ashpk20.testnet',
    master_account: 'ashpk20.testnet',
    alice_account: 'alice.ashpk20.testnet',
    orderbook_account: 'ashpk20.testnet'
};

class ApprovalTest {
    constructor() {
        this.testResults = [];
    }

    log(message) {
        console.log(`[${new Date().toISOString()}] ${message}`);
    }

    async nearCall(contract, method, args, signer, deposit = '0') {
        const cmd = `near call ${contract} ${method} '${JSON.stringify(args)}' --accountId ${signer} --deposit ${deposit} --networkId ${CONFIG.network}`;
        
        try {
            this.log(`📞 Calling: ${contract}.${method} as ${signer}`);
            const result = execSync(cmd, { encoding: 'utf8', timeout: 30000 });
            this.log(`✅ Success`);
            return result;
        } catch (error) {
            this.log(`❌ Failed: ${error.message}`);
            throw error;
        }
    }

    async nearView(contract, method, args = {}) {
        const cmd = `near view ${contract} ${method} '${JSON.stringify(args)}' --networkId ${CONFIG.network}`;
        
        try {
            const result = execSync(cmd, { encoding: 'utf8', timeout: 15000 });
            // Extract JSON from output
            const match = result.match(/('.*'|\{.*\}|\[.*\]|true|false|\d+)/s);
            return match ? JSON.parse(match[0].replace(/'/g, '"')) : null;
        } catch (error) {
            this.log(`⚠️  View failed: ${error.message}`);
            return null;
        }
    }

    async test(name, testFn) {
        this.log(`\n🧪 Test: ${name}`);
        try {
            await testFn();
            this.log(`✅ PASSED: ${name}`);
            this.testResults.push({ name, status: 'PASSED' });
        } catch (error) {
            this.log(`❌ FAILED: ${name} - ${error.message}`);
            this.testResults.push({ name, status: 'FAILED', error: error.message });
        }
    }

    async runTests() {
        this.log('🚀 Starting CTF Approval System Tests\n');

        // Test 1: Initialize Contract (if needed)
        await this.test('Initialize CTF Contract', async () => {
            try {
                // Try to view owner to see if already initialized
                const owner = await this.nearView(CONFIG.ctf_contract, 'owner_id');
                if (owner) {
                    this.log(`Contract already initialized with owner: ${owner}`);
                    return;
                }
            } catch (error) {
                // Contract needs initialization
            }

            await this.nearCall(
                CONFIG.ctf_contract,
                'new',
                {
                    owner_id: CONFIG.master_account,
                    usdc_contract: "3e2210e1184b45b64c8a434c0a7e7b23cc04ea7eb7a6c3c32520d03d4afcb8af"
                },
                CONFIG.master_account
            );

            // Verify initialization
            const owner = await this.nearView(CONFIG.ctf_contract, 'owner_id');
            if (owner !== CONFIG.master_account) {
                throw new Error(`Expected owner ${CONFIG.master_account}, got ${owner}`);
            }
        });

        // Test 2: Check Initial Approval State
        await this.test('Check Initial Approval State', async () => {
            const isApproved = await this.nearView(CONFIG.ctf_contract, 'is_approved_for_all', {
                owner: CONFIG.alice_account,
                operator: CONFIG.orderbook_account
            });

            if (isApproved === true) {
                this.log('⚠️  Approval already exists, this is fine for testing');
            } else {
                this.log('✅ No initial approval found (expected)');
            }
        });

        // Test 3: Set Approval for All
        await this.test('Set Approval for Orderbook', async () => {
            await this.nearCall(
                CONFIG.ctf_contract,
                'set_approval_for_all',
                {
                    operator: CONFIG.orderbook_account,
                    approved: true
                },
                CONFIG.alice_account
            );

            // Wait a moment for transaction to settle
            await new Promise(resolve => setTimeout(resolve, 2000));
        });

        // Test 4: Verify Approval is Set
        await this.test('Verify Approval is Set', async () => {
            const isApproved = await this.nearView(CONFIG.ctf_contract, 'is_approved_for_all', {
                owner: CONFIG.alice_account,
                operator: CONFIG.orderbook_account
            });

            if (isApproved !== true) {
                throw new Error(`Expected approval to be true, got ${isApproved}`);
            }

            this.log(`✅ ${CONFIG.alice_account} has approved ${CONFIG.orderbook_account}`);
        });

        // Test 5: Test Revoke Approval
        await this.test('Revoke Approval', async () => {
            await this.nearCall(
                CONFIG.ctf_contract,
                'set_approval_for_all',
                {
                    operator: CONFIG.orderbook_account,
                    approved: false
                },
                CONFIG.alice_account
            );

            // Wait for transaction
            await new Promise(resolve => setTimeout(resolve, 2000));

            const isApproved = await this.nearView(CONFIG.ctf_contract, 'is_approved_for_all', {
                owner: CONFIG.alice_account,
                operator: CONFIG.orderbook_account
            });

            if (isApproved === true) {
                throw new Error('Approval was not revoked');
            }

            this.log('✅ Approval successfully revoked');
        });

        // Test 6: Re-enable Approval for Final State
        await this.test('Re-enable Approval for Testing', async () => {
            await this.nearCall(
                CONFIG.ctf_contract,
                'set_approval_for_all',
                {
                    operator: CONFIG.orderbook_account,
                    approved: true
                },
                CONFIG.alice_account
            );

            // Wait for transaction
            await new Promise(resolve => setTimeout(resolve, 2000));

            const isApproved = await this.nearView(CONFIG.ctf_contract, 'is_approved_for_all', {
                owner: CONFIG.alice_account,
                operator: CONFIG.orderbook_account
            });

            if (isApproved !== true) {
                throw new Error('Failed to re-enable approval');
            }

            this.log('✅ Approval re-enabled for orderbook operations');
        });

        // Test 7: Create Test Condition for Transfer Testing
        await this.test('Create Test Condition', async () => {
            try {
                await this.nearCall(
                    CONFIG.ctf_contract,
                    'prepare_condition',
                    {
                        oracle: CONFIG.master_account,
                        question_id: "test_approval_condition",
                        outcome_slot_count: 2
                    },
                    CONFIG.master_account
                );

                const condition = await this.nearView(CONFIG.ctf_contract, 'get_condition', {
                    condition_id: `${CONFIG.master_account}:test_approval_condition`
                });

                if (!condition) {
                    throw new Error('Test condition not created');
                }

                this.log(`✅ Test condition created: ${condition.condition_id}`);
            } catch (error) {
                if (error.message.includes('already exists')) {
                    this.log('✅ Test condition already exists');
                } else {
                    throw error;
                }
            }
        });

        // Summary
        this.log('\n📊 TEST SUMMARY:');
        const passed = this.testResults.filter(r => r.status === 'PASSED').length;
        const failed = this.testResults.filter(r => r.status === 'FAILED').length;

        this.log(`✅ Passed: ${passed}`);
        this.log(`❌ Failed: ${failed}`);
        this.log(`📈 Success Rate: ${((passed / (passed + failed)) * 100).toFixed(1)}%`);

        if (failed === 0) {
            this.log('\n🎉 All tests passed! Approval system is working correctly.');
            this.log('🔧 The orderbook can now transfer tokens on behalf of approved users.');
            this.log('🎯 Ready for complete intent-to-orderbook flow testing.');
        } else {
            this.log('\n⚠️  Some tests failed. Check the logs above for details.');
        }

        return failed === 0;
    }
}

// Run the tests
async function main() {
    const tester = new ApprovalTest();
    const success = await tester.runTests();
    process.exit(success ? 0 : 1);
}

if (require.main === module) {
    main().catch(error => {
        console.error('Test runner failed:', error);
        process.exit(1);
    });
}

module.exports = ApprovalTest;