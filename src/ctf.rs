use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::collections::UnorderedMap;
use near_sdk::json_types::U128;
use near_sdk::serde::{Deserialize, Serialize};
use near_sdk::{env, near_bindgen, AccountId, Promise, PanicOnDefault};
use std::collections::HashMap;

// External contract interfaces for USDC transfers
#[near_sdk::ext_contract(ext_fungible_token)]
pub trait FungibleToken {
    fn ft_transfer(&mut self, receiver_id: AccountId, amount: U128, memo: Option<String>);
    fn ft_transfer_from(&mut self, sender_id: AccountId, receiver_id: AccountId, amount: U128, memo: Option<String>);
    fn ft_balance_of(&self, account_id: AccountId) -> U128;
}

#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone)]
#[serde(crate = "near_sdk::serde")]
pub struct Condition {
    pub condition_id: String,
    pub market_id: String,
    pub outcome_slot_count: u8,        // Always 2 for binary markets (NO=0, YES=1)
    pub oracle: AccountId,
    pub question_id: String,
    pub is_resolved: bool,
}

#[near_bindgen]
#[derive(BorshDeserialize, BorshSerialize, PanicOnDefault)]
pub struct ConditionalTokenFramework {
    pub owner_id: AccountId,
    pub conditions: UnorderedMap<String, Condition>,           // condition_id -> Condition
    pub positions: UnorderedMap<String, U128>,                 // position_id -> balance
    pub user_positions: UnorderedMap<AccountId, Vec<String>>,  // user -> position_ids[]
    pub usdc_contract: AccountId,                              // NEP-141 USDC contract
    pub total_collateral: UnorderedMap<String, U128>,          // condition_id -> total USDC locked
    pub payout_numerators: UnorderedMap<String, Vec<U128>>,    // condition_id -> [no_payout, yes_payout]
}

#[near_bindgen]
impl ConditionalTokenFramework {
    #[init]
    pub fn new(owner_id: AccountId, usdc_contract: AccountId) -> Self {
        Self {
            owner_id,
            conditions: UnorderedMap::new(b"c"),
            positions: UnorderedMap::new(b"p"),
            user_positions: UnorderedMap::new(b"u"),
            usdc_contract,
            total_collateral: UnorderedMap::new(b"t"),
            payout_numerators: UnorderedMap::new(b"n"),
        }
    }

    // Create new binary condition (YES/NO tokens)
    pub fn prepare_condition(
        &mut self,
        oracle: AccountId,
        question_id: String,
        outcome_slot_count: u8,  // Must be 2 for binary markets
    ) -> String {
        assert_eq!(outcome_slot_count, 2, "Only binary markets supported");
        
        let condition_id = format!("{}:{}", oracle, question_id);
        
        assert!(
            !self.conditions.get(&condition_id).is_some(),
            "Condition already exists"
        );

        let condition = Condition {
            condition_id: condition_id.clone(),
            market_id: String::new(), // Will be set by verifier contract
            outcome_slot_count,
            oracle,
            question_id,
            is_resolved: false,
        };

        self.conditions.insert(&condition_id, &condition);
        
        // Initialize total collateral to 0
        self.total_collateral.insert(&condition_id, &U128(0));
        
        env::log_str(&format!("Condition prepared: {}", condition_id));
        condition_id
    }

    // Split USDC into YES/NO positions (1 USDC -> 1 YES + 1 NO)
    #[payable]
    pub fn split_position(
        &mut self,
        collateral_token: AccountId,
        parent_collection_id: String, // Empty string for base collateral
        condition_id: String,
        partition: Vec<U128>,         // [no_amount, yes_amount] - must be equal
        amount: U128,                 // USDC amount to split
    ) -> Promise {
        assert_eq!(collateral_token, self.usdc_contract, "Invalid collateral token");
        assert_eq!(partition.len(), 2, "Binary markets require exactly 2 partitions");
        assert_eq!(partition[0], partition[1], "Partition amounts must be equal");
        assert_eq!(partition[0], amount, "Partition amount must equal total amount");

        let condition = self.conditions.get(&condition_id)
            .expect("Condition not found");
        assert!(!condition.is_resolved, "Cannot split after resolution");

        let caller = env::predecessor_account_id();
        
        // Generate position IDs
        let no_position_id = self.get_position_id(&collateral_token, &parent_collection_id, &condition_id, U128(0));
        let yes_position_id = self.get_position_id(&collateral_token, &parent_collection_id, &condition_id, U128(1));

        // Update position balances
        let current_no_balance = self.positions.get(&no_position_id).unwrap_or(U128(0));
        let current_yes_balance = self.positions.get(&yes_position_id).unwrap_or(U128(0));
        
        self.positions.insert(&no_position_id, &U128(current_no_balance.0 + amount.0));
        self.positions.insert(&yes_position_id, &U128(current_yes_balance.0 + amount.0));

        // Update user positions
        let mut user_positions = self.user_positions.get(&caller).unwrap_or_default();
        if !user_positions.contains(&no_position_id) {
            user_positions.push(no_position_id.clone());
        }
        if !user_positions.contains(&yes_position_id) {
            user_positions.push(yes_position_id.clone());
        }
        self.user_positions.insert(&caller, &user_positions);

        // Update total collateral
        let current_collateral = self.total_collateral.get(&condition_id).unwrap_or(U128(0));
        self.total_collateral.insert(&condition_id, &U128(current_collateral.0 + amount.0));

        env::log_str(&format!(
            "Split {} USDC into {} NO and {} YES tokens for condition {}",
            amount.0, amount.0, amount.0, condition_id
        ));

        // Transfer USDC from user to contract
        ext_fungible_token::ext(self.usdc_contract.clone())
            .ft_transfer_from(caller, env::current_account_id(), amount, Some("Split position".to_string()))
    }

    // Merge YES/NO positions back to USDC (1 YES + 1 NO -> 1 USDC)
    pub fn merge_positions(
        &mut self,
        collateral_token: AccountId,
        parent_collection_id: String,
        condition_id: String,
        partition: Vec<U128>,
        amount: U128,
    ) -> Promise {
        assert_eq!(collateral_token, self.usdc_contract, "Invalid collateral token");
        assert_eq!(partition.len(), 2, "Binary markets require exactly 2 partitions");
        assert_eq!(partition[0], partition[1], "Partition amounts must be equal");
        assert_eq!(partition[0], amount, "Partition amount must equal total amount");

        let caller = env::predecessor_account_id();
        
        // Generate position IDs
        let no_position_id = self.get_position_id(&collateral_token, &parent_collection_id, &condition_id, U128(0));
        let yes_position_id = self.get_position_id(&collateral_token, &parent_collection_id, &condition_id, U128(1));

        // Check user has sufficient positions
        let no_balance = self.positions.get(&no_position_id).unwrap_or(U128(0));
        let yes_balance = self.positions.get(&yes_position_id).unwrap_or(U128(0));
        
        assert!(no_balance.0 >= amount.0, "Insufficient NO tokens");
        assert!(yes_balance.0 >= amount.0, "Insufficient YES tokens");

        // Update position balances
        self.positions.insert(&no_position_id, &U128(no_balance.0 - amount.0));
        self.positions.insert(&yes_position_id, &U128(yes_balance.0 - amount.0));

        // Update total collateral
        let current_collateral = self.total_collateral.get(&condition_id).unwrap_or(U128(0));
        self.total_collateral.insert(&condition_id, &U128(current_collateral.0 - amount.0));

        env::log_str(&format!(
            "Merged {} NO and {} YES tokens into {} USDC for condition {}",
            amount.0, amount.0, amount.0, condition_id
        ));

        // Transfer USDC back to user
        ext_fungible_token::ext(self.usdc_contract.clone())
            .ft_transfer(caller, amount, Some("Merge positions".to_string()))
    }

    // Redeem winning positions after resolution
    pub fn redeem_positions(
        &mut self,
        collateral_token: AccountId,
        parent_collection_id: String,
        condition_id: String,
        index_sets: Vec<U128>,  // Which outcomes to redeem
    ) -> Promise {
        assert_eq!(collateral_token, self.usdc_contract, "Invalid collateral token");
        
        let condition = self.conditions.get(&condition_id)
            .expect("Condition not found");
        assert!(condition.is_resolved, "Condition not resolved yet");

        let payout_numerators = self.payout_numerators.get(&condition_id)
            .expect("Payout numerators not set");

        let caller = env::predecessor_account_id();
        let mut total_payout = 0u128;

        for index_set in index_sets {
            let position_id = self.get_position_id(&collateral_token, &parent_collection_id, &condition_id, index_set);
            let position_balance = self.positions.get(&position_id).unwrap_or(U128(0));
            
            if position_balance.0 > 0 {
                let payout_numerator = payout_numerators[index_set.0 as usize];
                let payout = (position_balance.0 * payout_numerator.0) / 1_000_000_000_000_000_000_000_000u128; // Normalize to 1.0
                
                total_payout += payout;
                
                // Clear the position
                self.positions.insert(&position_id, &U128(0));
            }
        }

        assert!(total_payout > 0, "No positions to redeem");

        env::log_str(&format!(
            "Redeemed positions worth {} USDC for condition {}",
            total_payout, condition_id
        ));

        // Transfer payout to user
        ext_fungible_token::ext(self.usdc_contract.clone())
            .ft_transfer(caller, U128(total_payout), Some("Redeem positions".to_string()))
    }

    // Resolve condition with winning outcome (called by oracle)
    pub fn report_payout_numerators(
        &mut self,
        condition_id: String,
        payout_numerators: Vec<U128>,  // [no_payout, yes_payout] - winner gets 1, loser gets 0
    ) {
        let mut condition = self.conditions.get(&condition_id)
            .expect("Condition not found");
        
        assert_eq!(env::predecessor_account_id(), condition.oracle, "Only oracle can resolve");
        assert!(!condition.is_resolved, "Already resolved");
        assert_eq!(payout_numerators.len(), 2, "Binary markets require exactly 2 payouts");

        // Validate payout numerators (should sum to 1.0 or be [0,1] or [1,0])
        let total: u128 = payout_numerators.iter().map(|x| x.0).sum();
        assert_eq!(total, 1_000_000_000_000_000_000_000_000u128, "Payout numerators must sum to 1.0");

        condition.is_resolved = true;
        self.conditions.insert(&condition_id, &condition);
        self.payout_numerators.insert(&condition_id, &payout_numerators);

        env::log_str(&format!(
            "Condition {} resolved with payouts: NO={}, YES={}",
            condition_id, payout_numerators[0].0, payout_numerators[1].0
        ));
    }

    // View methods
    pub fn balance_of(&self, owner: AccountId, position_id: String) -> U128 {
        self.positions.get(&position_id).unwrap_or(U128(0))
    }

    pub fn get_user_positions(&self, user: AccountId) -> Vec<String> {
        self.user_positions.get(&user).unwrap_or_default()
    }

    pub fn get_condition(&self, condition_id: String) -> Option<Condition> {
        self.conditions.get(&condition_id)
    }

    pub fn get_total_collateral(&self, condition_id: String) -> U128 {
        self.total_collateral.get(&condition_id).unwrap_or(U128(0))
    }

    pub fn get_payout_numerators(&self, condition_id: String) -> Option<Vec<U128>> {
        self.payout_numerators.get(&condition_id)
    }

    // Helper methods
    fn get_position_id(
        &self,
        collateral_token: &AccountId,
        collection_id: &String,
        condition_id: &String,
        index_set: U128,
    ) -> String {
        use near_sdk::env;
        
        let data = format!("{}:{}:{}:{}", collateral_token, collection_id, condition_id, index_set.0);
        let hash = env::sha256(data.as_bytes());
        format!("pos_{}", hex::encode(&hash[..8])) // Use first 8 bytes for shorter ID
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_sdk::test_utils::VMContextBuilder;
    use near_sdk::{testing_env, VMContext};

    fn get_context(predecessor: &str) -> VMContext {
        VMContextBuilder::new()
            .predecessor_account_id(predecessor.parse().unwrap())
            .build()
    }

    #[test]
    fn test_prepare_condition() {
        testing_env!(get_context("alice.testnet"));
        
        let mut contract = ConditionalTokenFramework::new(
            "owner.testnet".parse().unwrap(),
            "usdc.testnet".parse().unwrap(),
        );

        let condition_id = contract.prepare_condition(
            "oracle.testnet".parse().unwrap(),
            "will_btc_reach_100k".to_string(),
            2,
        );

        assert!(condition_id.contains("oracle.testnet"));
        assert!(condition_id.contains("will_btc_reach_100k"));
        
        let condition = contract.get_condition(condition_id).unwrap();
        assert_eq!(condition.outcome_slot_count, 2);
        assert!(!condition.is_resolved);
    }
}

