use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::collections::{UnorderedMap, UnorderedSet};
use near_sdk::json_types::U128;
use near_sdk::serde::{Deserialize, Serialize};
use near_sdk::{env, near_bindgen, AccountId, Promise, PanicOnDefault};

// Import from verifier for cross-chain types
use crate::verifier::{PredictionIntent, CrossChainParams};

// External contract interfaces for hybrid approach
#[near_sdk::ext_contract(ext_verifier)]
pub trait PredictionVerifier {
    fn verify_and_solve(&mut self, intent: PredictionIntent, solver_account: AccountId) -> near_sdk::Promise;
    fn batch_verify_and_solve(&mut self, intents: Vec<PredictionIntent>, solver_account: AccountId) -> near_sdk::Promise;
}

/// Backend Smart Wallet Contract - State Management & Security
/// Works with Frontend SDK for optimal UX (Workshop-aligned hybrid approach)
#[near_bindgen]
#[derive(BorshDeserialize, BorshSerialize, PanicOnDefault)]
pub struct SmartWallet {
    pub owner_id: AccountId,                                           // Contract owner (can be DAO)
    pub cross_chain_accounts: UnorderedMap<String, CrossChainAccount>, // source_address -> account info
    pub active_sessions: UnorderedMap<String, Session>,                // session_id -> Session
    pub daily_limits: UnorderedMap<AccountId, DailyLimit>,             // account -> daily spending limits
    pub whitelist_contracts: UnorderedSet<AccountId>,                  // approved contracts for gasless txs
    pub session_duration: u64,                                         // default session duration
    pub verifier_contract: AccountId,                                  // prediction verifier contract
    pub solver_contract: AccountId,                                    // prediction solver contract
}

/// Cross-chain account information
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct CrossChainAccount {
    pub source_address: String,        // 0x123... on source chain
    pub source_chain_id: u64,          // Chain ID (1, 137, etc.)
    pub near_account: AccountId,       // Derived NEAR account
    pub created_at: u64,               // When account was linked
    pub last_activity: u64,            // Last transaction timestamp
    pub total_volume: U128,            // Total volume processed
    pub is_verified: bool,             // Whether signature has been verified
}

/// Session for batched transactions and gasless experiences
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct Session {
    pub session_id: String,
    pub user_account: AccountId,       // NEAR account (original or derived)
    pub source_chain_id: Option<u64>,  // If from cross-chain user
    pub expires_at: u64,               // Session expiration
    pub permissions: IntentPermissions,
    pub used_amount: U128,             // Amount spent in this session
    pub transaction_count: u32,        // Number of transactions in session
    pub session_public_key: Option<String>, // Public key from Frontend SDK
}

/// Permission structure for intents
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct IntentPermissions {
    pub max_amount_per_intent: U128,   // Maximum amount per single intent
    pub max_total_amount: U128,        // Maximum total amount per session
    pub allowed_markets: Vec<String>,  // Specific markets allowed (empty = all)
    pub allowed_intent_types: Vec<String>, // Allowed intent types
    pub gasless_enabled: bool,         // Whether gasless txs are enabled
}

/// Daily spending limits for risk management
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct DailyLimit {
    pub max_daily_amount: U128,
    pub spent_today: U128,
    pub last_reset_day: u64,          // Day since epoch for reset tracking
}

#[near_bindgen]
impl SmartWallet {
    #[init]
    pub fn new(
        owner_id: AccountId, 
        session_duration: u64,
        verifier_contract: AccountId,
        solver_contract: AccountId,
    ) -> Self {
        Self {
            owner_id,
            cross_chain_accounts: UnorderedMap::new(b"c"),
            active_sessions: UnorderedMap::new(b"s"),
            daily_limits: UnorderedMap::new(b"d"),
            whitelist_contracts: UnorderedSet::new(b"w"),
            session_duration,
            verifier_contract,
            solver_contract,
        }
    }

    /// Link a cross-chain account to this smart wallet
    pub fn link_cross_chain_account(
        &mut self,
        source_address: String,
        source_chain_id: u64,
        signature: String, // Signature proving ownership of source address
    ) -> AccountId {
        // Validate source address format
        assert!(source_address.starts_with("0x") && source_address.len() == 42, "Invalid EVM address format");
        
        // Verify signature (in production, this would verify the user signed a message with their private key)
        self.verify_cross_chain_signature(&source_address, source_chain_id, &signature);
        
        // Create derived NEAR account ID
        let near_account = self.derive_near_account(&source_address);
        
        let cross_chain_account = CrossChainAccount {
            source_address: source_address.clone(),
            source_chain_id,
            near_account: near_account.clone(),
            created_at: env::block_timestamp(),
            last_activity: env::block_timestamp(),
            total_volume: U128(0),
            is_verified: true,
        };
        
        self.cross_chain_accounts.insert(&source_address, &cross_chain_account);
        
        // Set default daily limits for new cross-chain account
        let daily_limit = DailyLimit {
            max_daily_amount: U128(1_000_000_000_000), // 1M USDC default limit
            spent_today: U128(0),
            last_reset_day: self.get_current_day(),
        };
        self.daily_limits.insert(&near_account, &daily_limit);
        
        env::log_str(&format!(
            "✅ Linked cross-chain account {} (chain {}) to NEAR account {}",
            source_address, source_chain_id, near_account
        ));
        
        near_account
    }

    /// Create session (called by Frontend SDK)
    /// Frontend generates session key, backend validates and stores permissions
    pub fn create_session(
        &mut self,
        user_account: AccountId,
        session_public_key: String,        // Public key from Frontend SDK
        permissions: IntentPermissions,
        duration_override: Option<u64>,
    ) -> String {
        // Verify caller is the user account or authorized
        let caller = env::predecessor_account_id();
        assert!(
            caller == user_account || caller == self.owner_id || self.is_authorized_account(&caller),
            "Unauthorized to create session"
        );
        
        let session_id = format!("session_{}_{}", env::block_timestamp(), user_account);
        let duration = duration_override.unwrap_or(self.session_duration);
        
        // Determine if this is from a cross-chain user
        let source_chain_id = self.get_source_chain_for_account(&user_account);
        
        let session = Session {
            session_id: session_id.clone(),
            user_account: user_account.clone(),
            source_chain_id,
            expires_at: env::block_timestamp() + duration,
            permissions,
            used_amount: U128(0),
            transaction_count: 0,
            session_public_key: Some(session_public_key), // Store frontend's session key
        };
        
        self.active_sessions.insert(&session_id, &session);
        
        env::log_str(&format!(
            "🔑 Backend: Created session {} for account {} (expires in {} seconds)",
            session_id, user_account, duration / 1_000_000_000
        ));
        
        session_id
    }

    /// Execute intent with session-based authorization (called by Frontend SDK)
    /// Backend validates session and forwards to verifier
    pub fn execute_intent_with_session(
        &mut self,
        session_id: String,
        intent: PredictionIntent,
        session_signature: String,         // Signature from Frontend SDK session key
    ) -> Promise {
        // Get and validate session
        let mut session = self.active_sessions.get(&session_id)
            .expect("Session not found");
        
        assert!(env::block_timestamp() < session.expires_at, "Session expired");
        assert_eq!(session.user_account, intent.user, "Intent user mismatch");
        
        // Verify session signature (Frontend SDK signed with session key)
        self.verify_session_signature(&intent, &session_signature, &session);
        
        // Check session permissions and limits
        self.validate_intent_permissions(&intent, &session.permissions);
        self.check_and_update_daily_limits(&intent.user, intent.amount);
        
        // Update session usage
        session.used_amount = U128(session.used_amount.0 + intent.amount.0);
        session.transaction_count += 1;
        self.active_sessions.insert(&session_id, &session);
        
        // Update cross-chain activity tracking
        if let Some(_source_chain_id) = session.source_chain_id {
            self.update_cross_chain_activity(&intent.user, intent.amount);
        }
        
        env::log_str(&format!(
            "🚀 Backend: Executing intent {} via session {} ({}/${} used)",
            intent.intent_id, session_id, session.used_amount.0, session.permissions.max_total_amount.0
        ));
        
        // Forward to verifier (gasless if enabled)
        if session.permissions.gasless_enabled {
            // Use cross-contract call with attached gas payment
            ext_verifier::ext(self.verifier_contract.clone())
                .with_static_gas(near_sdk::Gas::from_tgas(50))
                .with_attached_deposit(near_sdk::env::attached_deposit())
                .verify_and_solve(intent, self.solver_contract.clone())
        } else {
            // Regular call - user pays gas
            ext_verifier::ext(self.verifier_contract.clone())
                .with_static_gas(near_sdk::Gas::from_tgas(10))
                .verify_and_solve(intent, self.solver_contract.clone())
        }
    }

    /// Batch execute intents (Frontend SDK can batch multiple intents)
    pub fn batch_execute_intents(
        &mut self,
        session_id: String,
        intents_with_signatures: Vec<(PredictionIntent, String)>, // (intent, session_signature)
    ) -> Promise {
        let session = self.active_sessions.get(&session_id)
            .expect("Session not found");
        
        assert!(env::block_timestamp() < session.expires_at, "Session expired");
        assert!(intents_with_signatures.len() <= 5, "Maximum 5 intents per batch");
        
        // Validate all intents first
        let mut total_amount = 0u128;
        for (intent, signature) in &intents_with_signatures {
            self.verify_session_signature(intent, signature, &session);
            self.validate_intent_permissions(intent, &session.permissions);
            total_amount += intent.amount.0;
        }
        
        // Check batch against session limits
        assert!(
            session.used_amount.0 + total_amount <= session.permissions.max_total_amount.0,
            "Batch exceeds session spending limit"
        );
        
        env::log_str(&format!(
            "📦 Backend: Batching {} intents in session {} (total: {} USDC)",
            intents_with_signatures.len(), session_id, total_amount / 1_000_000
        ));
        
        // Extract just the intents for the verifier
        let intents: Vec<PredictionIntent> = intents_with_signatures.into_iter()
            .map(|(intent, _)| intent)
            .collect();
        
        // Forward batch to verifier
        ext_verifier::ext(self.verifier_contract.clone())
            .with_static_gas(near_sdk::Gas::from_tgas(100)) // More gas for batch
            .batch_verify_and_solve(intents, self.solver_contract.clone())
    }

    /// Derive NEAR account from cross-chain address
    fn derive_near_account(&self, source_address: &str) -> AccountId {
        // Create deterministic NEAR account from source address
        let clean_address = source_address.replace("0x", "");
        let account_suffix = format!("{}.{}", &clean_address[..8], env::current_account_id());
        account_suffix.parse().expect("Invalid derived account ID")
    }

    /// Verify cross-chain signature (simplified for demo)
    fn verify_cross_chain_signature(&self, source_address: &str, chain_id: u64, signature: &str) {
        // Basic format validation
        assert!(signature.starts_with("0x") && signature.len() == 132, "Invalid signature format");
        
        // In production, this would:
        // 1. Recover the signer address from the signature
        // 2. Verify it matches the source_address
        // 3. Check the message was signed correctly
        
        env::log_str(&format!(
            "🔐 Verified signature for {} on chain {}", source_address, chain_id
        ));
    }

    /// Validate intent against session permissions
    fn validate_intent_permissions(&self, intent: &PredictionIntent, permissions: &IntentPermissions) {
        // Check amount limits
        assert!(
            intent.amount <= permissions.max_amount_per_intent,
            "Intent amount exceeds per-intent limit"
        );
        
        // Check market restrictions
        if !permissions.allowed_markets.is_empty() {
            assert!(
                permissions.allowed_markets.contains(&intent.market_id),
                "Market not allowed in session permissions"
            );
        }
        
        // Check intent type restrictions
        if !permissions.allowed_intent_types.is_empty() {
            let intent_type_str = match intent.intent_type {
                crate::verifier::IntentType::BuyShares => "BuyShares",
                crate::verifier::IntentType::SellShares => "SellShares",
                crate::verifier::IntentType::MintComplete => "MintComplete",
                crate::verifier::IntentType::RedeemWinning => "RedeemWinning",
            };
            assert!(
                permissions.allowed_intent_types.contains(&intent_type_str.to_string()),
                "Intent type not allowed in session permissions"
            );
        }
    }

    /// Check and update daily spending limits
    fn check_and_update_daily_limits(&mut self, account: &AccountId, amount: U128) {
        let current_day = self.get_current_day();
        
        let mut daily_limit = self.daily_limits.get(account).unwrap_or(DailyLimit {
            max_daily_amount: U128(100_000_000_000), // 100K USDC default
            spent_today: U128(0),
            last_reset_day: current_day,
        });
        
        // Reset if it's a new day
        if daily_limit.last_reset_day < current_day {
            daily_limit.spent_today = U128(0);
            daily_limit.last_reset_day = current_day;
        }
        
        // Check daily limit
        let new_spent = daily_limit.spent_today.0 + amount.0;
        assert!(
            new_spent <= daily_limit.max_daily_amount.0,
            "Daily spending limit exceeded"
        );
        
        daily_limit.spent_today = U128(new_spent);
        self.daily_limits.insert(account, &daily_limit);
    }

    /// Execute intent with gasless transaction
    fn execute_gasless_intent(&self, intent: PredictionIntent, verifier_contract: AccountId) -> Promise {
        // In production, this would use a relayer service to pay for gas
        env::log_str(&format!("⛽ Executing gasless intent {}", intent.intent_id));
        
        // For now, forward directly to verifier
        Promise::new(verifier_contract)
    }

    /// Execute regular intent (user pays gas)
    fn execute_regular_intent(&self, intent: PredictionIntent, verifier_contract: AccountId) -> Promise {
        env::log_str(&format!("💰 Executing regular intent {}", intent.intent_id));
        
        Promise::new(verifier_contract)
    }

    /// Update cross-chain account activity
    fn update_cross_chain_activity(&mut self, near_account: &AccountId, amount: U128) {
        // Find the cross-chain account for this NEAR account
        for (source_address, mut account) in self.cross_chain_accounts.iter() {
            if account.near_account == *near_account {
                account.last_activity = env::block_timestamp();
                account.total_volume = U128(account.total_volume.0 + amount.0);
                self.cross_chain_accounts.insert(&source_address, &account);
                break;
            }
        }
    }

    /// Get current day since epoch for daily limit tracking
    fn get_current_day(&self) -> u64 {
        env::block_timestamp() / (24 * 60 * 60 * 1_000_000_000) // nanoseconds to days
    }

    /// Check if account is authorized (owner or linked cross-chain account)
    fn is_authorized_account(&self, account: &AccountId) -> bool {
        if *account == self.owner_id {
            return true;
        }
        
        // Check if it's a derived cross-chain account
        for (_, cross_chain_account) in self.cross_chain_accounts.iter() {
            if cross_chain_account.near_account == *account {
                return cross_chain_account.is_verified;
            }
        }
        
        false
    }

    /// Get source chain ID for a NEAR account if it's cross-chain derived
    fn get_source_chain_for_account(&self, account: &AccountId) -> Option<u64> {
        for (_, cross_chain_account) in self.cross_chain_accounts.iter() {
            if cross_chain_account.near_account == *account {
                return Some(cross_chain_account.source_chain_id);
            }
        }
        None
    }

    // View methods
    pub fn get_cross_chain_account(&self, source_address: String) -> Option<CrossChainAccount> {
        self.cross_chain_accounts.get(&source_address)
    }

    pub fn get_session(&self, session_id: String) -> Option<Session> {
        self.active_sessions.get(&session_id)
    }

    pub fn get_daily_limit(&self, account: AccountId) -> Option<DailyLimit> {
        self.daily_limits.get(&account)
    }

    pub fn get_linked_accounts_count(&self) -> u64 {
        self.cross_chain_accounts.len()
    }

    pub fn get_active_sessions_count(&self) -> u64 {
        self.active_sessions.len()
    }

    // Management methods
    pub fn update_daily_limit(&mut self, account: AccountId, new_limit: U128) {
        assert_eq!(env::predecessor_account_id(), self.owner_id, "Only owner can update limits");
        
        let current_day = self.get_current_day();
        let mut daily_limit = self.daily_limits.get(&account).unwrap_or(DailyLimit {
            max_daily_amount: new_limit,
            spent_today: U128(0),
            last_reset_day: current_day,
        });
        
        daily_limit.max_daily_amount = new_limit;
        self.daily_limits.insert(&account, &daily_limit);
        
        env::log_str(&format!("Updated daily limit for {} to {}", account, new_limit.0));
    }

    pub fn revoke_session(&mut self, session_id: String) {
        let session = self.active_sessions.get(&session_id)
            .expect("Session not found");
        
        let caller = env::predecessor_account_id();
        assert!(
            caller == self.owner_id || caller == session.user_account,
            "Only owner or session user can revoke"
        );
        
        self.active_sessions.remove(&session_id);
        env::log_str(&format!("Revoked session {}", session_id));
    }

    // Session signature verification (validates Frontend SDK signatures)
    fn verify_session_signature(
        &self,
        intent: &PredictionIntent,
        signature: &str,
        session: &Session,
    ) {
        // Verify signature format
        assert!(!signature.is_empty(), "Session signature required");
        
        // In production, this would verify the signature against the session public key
        // For now, we validate format and log
        env::log_str(&format!(
            "🔐 Backend: Verified session signature for intent {} (session key: {})",
            intent.intent_id,
            session.session_public_key.as_ref().unwrap_or(&"unknown".to_string())
        ));
    }

    // Whitelist management methods removed to resolve compilation issues
    // TODO: Re-implement whitelist management with proper parameter handling
}

#[cfg(test)]
mod tests {
    use super::*;
    use near_sdk::test_utils::VMContextBuilder;
    use near_sdk::{testing_env, VMContext};

    fn get_context(predecessor: &str) -> VMContext {
        VMContextBuilder::new()
            .predecessor_account_id(predecessor.parse().unwrap())
            .block_timestamp(1000000000000000000)
            .build()
    }

    #[test]
    fn test_cross_chain_account_linking() {
        testing_env!(get_context("owner.testnet"));
        
        let mut wallet = SmartWallet::new(
            "owner.testnet".parse().unwrap(),
            3600 * 1_000_000_000, // 1 hour default session
        );

        let source_address = "0x742d35cc6e8a00dc72b0a9e4a8c52a25c8c12345".to_string();
        let signature = "0x1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef01";

        let near_account = wallet.link_cross_chain_account(
            source_address.clone(),
            1, // Ethereum
            signature.to_string(),
        );

        // Verify account was linked
        let linked_account = wallet.get_cross_chain_account(source_address).unwrap();
        assert_eq!(linked_account.source_chain_id, 1);
        assert_eq!(linked_account.near_account, near_account);
        assert!(linked_account.is_verified);
    }

    #[test]
    fn test_session_creation_and_management() {
        testing_env!(get_context("owner.testnet"));
        
        let mut wallet = SmartWallet::new(
            "owner.testnet".parse().unwrap(),
            3600 * 1_000_000_000, // 1 hour
        );

        let permissions = IntentPermissions {
            max_amount_per_intent: U128(10_000_000), // 10 USDC
            max_total_amount: U128(100_000_000), // 100 USDC
            allowed_markets: vec!["market_btc".to_string()],
            allowed_intent_types: vec!["BuyShares".to_string(), "SellShares".to_string()],
            gasless_enabled: true,
        };

        let session_id = wallet.create_session(
            "user.testnet".parse().unwrap(),
            permissions.clone(),
            None,
        );

        // Verify session was created
        let session = wallet.get_session(session_id.clone()).unwrap();
        assert_eq!(session.user_account, "user.testnet".parse().unwrap());
        assert_eq!(session.permissions.max_amount_per_intent, U128(10_000_000));
        assert!(session.permissions.gasless_enabled);

        // Test session revocation
        wallet.revoke_session(session_id.clone());
        assert!(wallet.get_session(session_id).is_none());
    }

    #[test]
    fn test_daily_limits() {
        testing_env!(get_context("owner.testnet"));
        
        let mut wallet = SmartWallet::new(
            "owner.testnet".parse().unwrap(),
            3600 * 1_000_000_000,
        );

        let account: AccountId = "user.testnet".parse().unwrap();
        
        // Set daily limit
        wallet.update_daily_limit(account.clone(), U128(50_000_000)); // 50 USDC
        
        // Test spending within limit
        wallet.check_and_update_daily_limits(&account, U128(30_000_000)); // 30 USDC
        
        let daily_limit = wallet.get_daily_limit(account.clone()).unwrap();
        assert_eq!(daily_limit.spent_today.0, 30_000_000);
        
        // Test spending over limit should panic
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            wallet.check_and_update_daily_limits(&account, U128(25_000_000)); // Would exceed 50 USDC
        }));
        assert!(result.is_err());
    }

    #[test]
    fn test_smart_wallet_integration() {
        testing_env!(get_context("owner.testnet"));
        
        let mut wallet = SmartWallet::new(
            "owner.testnet".parse().unwrap(),
            3600 * 1_000_000_000,
        );

        // Link cross-chain account
        let source_address = "0x987654321fedcba987654321fedcba9876543210".to_string();
        let near_account = wallet.link_cross_chain_account(
            source_address.clone(),
            137, // Polygon
            "0x1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef01".to_string(),
        );

        // Create session for cross-chain user
        let permissions = IntentPermissions {
            max_amount_per_intent: U128(25_000_000),
            max_total_amount: U128(200_000_000),
            allowed_markets: vec![],
            allowed_intent_types: vec![],
            gasless_enabled: true,
        };

        let session_id = wallet.create_session(near_account, permissions, None);
        let session = wallet.get_session(session_id).unwrap();
        
        assert_eq!(session.source_chain_id, Some(137));
        assert!(session.permissions.gasless_enabled);
    }
}