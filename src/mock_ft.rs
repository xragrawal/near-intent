use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::collections::{LookupMap, UnorderedMap};
use near_sdk::{env, near_bindgen, AccountId, PanicOnDefault, PromiseOrValue, BorshStorageKey, json_types::U128};
use near_sdk::serde_json::json;

type Balance = u128;

#[derive(BorshStorageKey, BorshSerialize)]
enum StorageKey {
    Balances,
    Allowances,
    AllowanceInner { owner: AccountId },
    Metadata,
}

#[derive(BorshDeserialize, BorshSerialize, Clone)]
pub struct FungibleTokenMetadata {
    pub spec: String,
    pub name: String,
    pub symbol: String,
    pub icon: Option<String>,
    pub reference: Option<String>,
    pub reference_hash: Option<Vec<u8>>,
    pub decimals: u8,
}

#[cfg(test)]
#[near_bindgen]
#[derive(BorshDeserialize, BorshSerialize, PanicOnDefault)]
pub struct MockFungibleToken {
    pub owner_id: AccountId,
    pub total_supply: Balance,
    pub balances: LookupMap<AccountId, Balance>,
    pub allowances: UnorderedMap<AccountId, LookupMap<AccountId, Balance>>, // owner -> (spender -> amount)
    pub metadata: FungibleTokenMetadata,
}

#[cfg(test)]
#[near_bindgen]
impl MockFungibleToken {
    #[init]
    pub fn new(owner_id: AccountId, name: String, symbol: String, decimals: u8, initial_supply: U128) -> Self {
        let mut this = Self {
            owner_id: owner_id.clone(),
            total_supply: initial_supply.0,
            balances: LookupMap::new(StorageKey::Balances),
            allowances: UnorderedMap::new(StorageKey::Allowances),
            metadata: FungibleTokenMetadata {
                spec: "ft-1.0.0".to_string(),
                name,
                symbol,
                icon: None,
                reference: None,
                reference_hash: None,
                decimals,
            },
        };
        this.balances.insert(&owner_id, &initial_supply.0);
        this
    }

    pub fn ft_metadata(&self) -> near_sdk::serde_json::Value {
        near_sdk::serde_json::json!({
            "spec": self.metadata.spec,
            "name": self.metadata.name,
            "symbol": self.metadata.symbol,
            "icon": self.metadata.icon,
            "reference": self.metadata.reference,
            "reference_hash": self.metadata.reference_hash,
            "decimals": self.metadata.decimals
        })
    }

    pub fn ft_total_supply(&self) -> U128 {
        U128(self.total_supply)
    }

    pub fn ft_balance_of(&self, account_id: AccountId) -> U128 {
        U128(self.balances.get(&account_id).unwrap_or(0))
    }

    pub fn ft_transfer(&mut self, receiver_id: AccountId, amount: U128, _memo: Option<String>) {
        let sender = env::predecessor_account_id();
        assert_ne!(sender, receiver_id, "Cannot transfer to self");
        self.internal_transfer(&sender, &receiver_id, amount.0);
    }

    // Non-standard approve to support pull-based transfers
    pub fn approve(&mut self, spender: AccountId, amount: U128) {
        let owner = env::predecessor_account_id();
        assert_ne!(owner, spender, "Cannot approve self");
        let mut inner = self.allowances.get(&owner).unwrap_or(LookupMap::new(StorageKey::AllowanceInner { owner: owner.clone() }));
        inner.insert(&spender, &amount.0);
        self.allowances.insert(&owner, &inner);
    }

    // Non-standard: used by CTF contract
    pub fn ft_transfer_from(&mut self, owner_id: AccountId, receiver_id: AccountId, amount: U128, _memo: Option<String>) {
        let spender = env::predecessor_account_id();
        assert_ne!(owner_id, receiver_id, "Cannot transfer to self");
        assert!(amount.0 > 0, "Transfer amount must be positive");
        self.internal_spend_allowance(&owner_id, &spender, amount.0);
        self.internal_transfer(&owner_id, &receiver_id, amount.0);
    }

    // View allowance for spender
    pub fn allowance(&self, owner_id: AccountId, spender_id: AccountId) -> U128 {
        self.allowances
            .get(&owner_id)
            .and_then(|inner| inner.get(&spender_id))
            .map(|amount| U128(amount))
            .unwrap_or(U128(0))
    }

    // Helper mint function for tests/admin
    pub fn mint(&mut self, account_id: AccountId, amount: U128) {
        self.assert_owner();
        assert!(amount.0 > 0, "Mint amount must be positive");
        
        let current_balance = self.balances.get(&account_id).unwrap_or(0);
        let new_balance = current_balance.checked_add(amount.0).expect("Balance overflow");
        let new_total_supply = self.total_supply.checked_add(amount.0).expect("Total supply overflow");
        
        self.balances.insert(&account_id, &new_balance);
        self.total_supply = new_total_supply;
    }

    fn internal_transfer(&mut self, sender: &AccountId, receiver: &AccountId, amount: Balance) {
        assert!(amount > 0, "Amount must be > 0");
        
        let sender_balance = self.balances.get(sender).unwrap_or(0);
        assert!(sender_balance >= amount, "Insufficient balance");
        
        let receiver_balance = self.balances.get(receiver).unwrap_or(0);
        let new_receiver_balance = receiver_balance.checked_add(amount).expect("Receiver balance overflow");
        
        self.balances.insert(sender, &(sender_balance - amount));
        self.balances.insert(receiver, &new_receiver_balance);
    }

    fn internal_spend_allowance(&mut self, owner: &AccountId, spender: &AccountId, amount: Balance) {
        let mut inner = self.allowances.get(owner).expect("No allowance set for owner");
        let current = inner.get(spender).unwrap_or(0);
        assert!(current >= amount, "Allowance too low");
        inner.insert(spender, &(current - amount));
        self.allowances.insert(owner, &inner);
    }

    // Minimal ft_transfer_call handler compatibility
    pub fn ft_transfer_call(&mut self, receiver_id: AccountId, amount: U128, _memo: Option<String>, _msg: String) -> PromiseOrValue<U128> {
        // For simplicity, just perform a normal transfer and return 0 unused
        let sender = env::predecessor_account_id();
        assert_ne!(sender, receiver_id, "Cannot transfer to self");
        self.internal_transfer(&sender, &receiver_id, amount.0);
        PromiseOrValue::Value(U128(0))
    }

    fn assert_owner(&self) {
        assert_eq!(env::predecessor_account_id(), self.owner_id, "Only owner");
    }
}
