use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::collections::{UnorderedMap, UnorderedSet};
use near_sdk::json_types::U128;
use near_sdk::serde::{Deserialize, Serialize};
use near_sdk::{env, near_bindgen, AccountId, PanicOnDefault};

/// Cross-chain transaction monitoring and progress tracking
#[near_bindgen]
#[derive(BorshDeserialize, BorshSerialize, PanicOnDefault)]
pub struct CrossChainMonitor {
    pub owner_id: AccountId,
    pub bridge_transactions: UnorderedMap<String, BridgeTransaction>,    // intent_id -> transaction
    pub failed_transactions: UnorderedMap<String, FailedTransaction>,   // intent_id -> failure info
    pub progress_tracking: UnorderedMap<String, ProgressTracker>,       // intent_id -> progress
    pub retry_queue: UnorderedSet<String>,                              // intent_ids for retry
    pub alert_thresholds: AlertThresholds,
    pub monitoring_enabled: bool,
}

/// Bridge transaction information
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct BridgeTransaction {
    pub intent_id: String,
    pub source_chain_id: u64,
    pub target_chain_id: u64,
    pub source_tx_hash: Option<String>,     // Transaction hash on source chain
    pub target_tx_hash: Option<String>,     // Transaction hash on target chain
    pub amount: U128,
    pub user: AccountId,
    pub source_address: String,             // Original user address
    pub status: BridgeStatus,
    pub created_at: u64,
    pub updated_at: u64,
    pub confirmations: u32,
    pub required_confirmations: u32,
    pub fee_paid: U128,
    pub retry_count: u32,
    pub estimated_completion: Option<u64>,  // Estimated completion timestamp
}

/// Failed transaction details
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct FailedTransaction {
    pub intent_id: String,
    pub failure_reason: String,
    pub failure_code: FailureCode,
    pub failed_at: u64,
    pub retry_count: u32,
    pub max_retries: u32,
    pub can_retry: bool,
    pub user_notified: bool,
    pub recovery_action: Option<RecoveryAction>,
}

/// Progress tracking for multi-step cross-chain operations
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct ProgressTracker {
    pub intent_id: String,
    pub total_steps: u8,
    pub completed_steps: u8,
    pub current_step: String,
    pub step_details: Vec<StepDetail>,
    pub estimated_total_time: u64,         // Estimated total time in nanoseconds
    pub elapsed_time: u64,                 // Time elapsed since start
    pub started_at: u64,
}

/// Individual step in cross-chain process
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct StepDetail {
    pub step_name: String,
    pub status: StepStatus,
    pub started_at: Option<u64>,
    pub completed_at: Option<u64>,
    pub error_message: Option<String>,
    pub transaction_hash: Option<String>,
    pub retry_count: u32,
}

/// Bridge transaction status
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(crate = "near_sdk::serde")]
pub enum BridgeStatus {
    Initiated,      // Transaction initiated but not confirmed
    Confirming,     // Waiting for confirmations
    Bridging,       // Being processed by bridge
    Completing,     // Finalizing on target chain
    Completed,      // Successfully completed
    Failed,         // Failed and cannot retry
    Retrying,       // Currently retrying after failure
    Cancelled,      // Cancelled by user
}

/// Step status in progress tracking
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(crate = "near_sdk::serde")]
pub enum StepStatus {
    Pending,        // Not started yet
    InProgress,     // Currently executing
    Completed,      // Successfully completed
    Failed,         // Failed (may retry)
    Skipped,        // Skipped (not applicable)
}

/// Failure codes for categorizing errors
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(crate = "near_sdk::serde")]
pub enum FailureCode {
    InsufficientFunds,      // Not enough balance for fees
    BridgeTimeout,          // Bridge operation timed out
    InvalidSignature,       // Signature verification failed
    NetworkCongestion,      // High gas prices/network issues
    BridgeOffline,          // Bridge service unavailable
    InvalidRecipient,       // Target address invalid
    AmountTooSmall,         // Below minimum bridge amount
    RateLimited,            // Too many requests
    UnknownError,           // Unclassified error
}

/// Recovery actions for failed transactions
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct RecoveryAction {
    pub action_type: RecoveryType,
    pub description: String,
    pub estimated_cost: U128,
    pub requires_user_approval: bool,
}

/// Types of recovery actions
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(crate = "near_sdk::serde")]
pub enum RecoveryType {
    Retry,              // Simple retry with same parameters
    RetryWithHigherFee, // Retry with higher gas/bridge fee
    ManualIntervention, // Requires manual processing
    Refund,            // Refund to user
    AlternateBridge,   // Try different bridge
}

/// Alert thresholds for monitoring
#[derive(BorshDeserialize, BorshSerialize, Serialize, Deserialize, Clone, Debug)]
#[serde(crate = "near_sdk::serde")]
pub struct AlertThresholds {
    pub max_processing_time: u64,     // Alert if transaction takes longer than this
    pub max_retry_count: u32,         // Alert if retries exceed this
    pub min_confirmation_time: u64,   // Alert if confirmations take longer
    pub failure_rate_threshold: f64,  // Alert if failure rate exceeds this %
}

#[near_bindgen]
impl CrossChainMonitor {
    #[init]
    pub fn new(owner_id: AccountId) -> Self {
        Self {
            owner_id,
            bridge_transactions: UnorderedMap::new(b"b"),
            failed_transactions: UnorderedMap::new(b"f"), 
            progress_tracking: UnorderedMap::new(b"p"),
            retry_queue: UnorderedSet::new(b"q"),
            alert_thresholds: AlertThresholds {
                max_processing_time: 30 * 60 * 1_000_000_000, // 30 minutes
                max_retry_count: 5,
                min_confirmation_time: 10 * 60 * 1_000_000_000, // 10 minutes
                failure_rate_threshold: 5.0, // 5%
            },
            monitoring_enabled: true,
        }
    }

    /// Start tracking a new cross-chain transaction
    pub fn start_tracking(
        &mut self,
        intent_id: String,
        source_chain_id: u64,
        target_chain_id: u64,
        amount: U128,
        user: AccountId,
        source_address: String,
        required_confirmations: u32,
    ) {
        assert!(self.monitoring_enabled, "Monitoring is disabled");
        
        let bridge_transaction = BridgeTransaction {
            intent_id: intent_id.clone(),
            source_chain_id,
            target_chain_id,
            source_tx_hash: None,
            target_tx_hash: None,
            amount,
            user: user.clone(),
            source_address,
            status: BridgeStatus::Initiated,
            created_at: env::block_timestamp(),
            updated_at: env::block_timestamp(),
            confirmations: 0,
            required_confirmations,
            fee_paid: U128(0),
            retry_count: 0,
            estimated_completion: Some(env::block_timestamp() + self.alert_thresholds.max_processing_time),
        };

        let progress_tracker = ProgressTracker {
            intent_id: intent_id.clone(),
            total_steps: 5, // Signature verification, bridge initiation, confirmation, completion, settlement
            completed_steps: 0,
            current_step: "Signature Verification".to_string(),
            step_details: self.initialize_step_details(),
            estimated_total_time: self.alert_thresholds.max_processing_time,
            elapsed_time: 0,
            started_at: env::block_timestamp(),
        };

        self.bridge_transactions.insert(&intent_id, &bridge_transaction);
        self.progress_tracking.insert(&intent_id, &progress_tracker);

        env::log_str(&format!(
            "📊 Started tracking cross-chain transaction {} ({} -> {})",
            intent_id, source_chain_id, target_chain_id
        ));
    }

    /// Update transaction status
    pub fn update_status(
        &mut self,
        intent_id: String,
        status: BridgeStatus,
        tx_hash: Option<String>,
        confirmations: Option<u32>,
    ) {
        let mut transaction = self.bridge_transactions.get(&intent_id)
            .expect("Transaction not found");

        transaction.status = status.clone();
        transaction.updated_at = env::block_timestamp();
        
        if let Some(hash) = tx_hash {
            if transaction.source_tx_hash.is_none() {
                transaction.source_tx_hash = Some(hash);
            } else {
                transaction.target_tx_hash = Some(hash);
            }
        }

        if let Some(conf) = confirmations {
            transaction.confirmations = conf;
        }

        self.bridge_transactions.insert(&intent_id, &transaction);

        // Update progress
        self.update_progress_for_status(&intent_id, &status);

        env::log_str(&format!(
            "📈 Updated transaction {} status to {:?} (confirmations: {}/{})",
            intent_id, status, transaction.confirmations, transaction.required_confirmations
        ));
    }

    /// Mark transaction as failed and determine recovery action
    pub fn mark_failed(
        &mut self,
        intent_id: String,
        failure_reason: String,
        failure_code: FailureCode,
    ) {
        let mut transaction = self.bridge_transactions.get(&intent_id)
            .expect("Transaction not found");

        transaction.status = BridgeStatus::Failed;
        transaction.updated_at = env::block_timestamp();

        let recovery_action = self.determine_recovery_action(&failure_code, transaction.retry_count);
        let can_retry = matches!(recovery_action.action_type, RecoveryType::Retry | RecoveryType::RetryWithHigherFee);

        let failed_transaction = FailedTransaction {
            intent_id: intent_id.clone(),
            failure_reason: failure_reason.clone(),
            failure_code,
            failed_at: env::block_timestamp(),
            retry_count: transaction.retry_count,
            max_retries: self.alert_thresholds.max_retry_count,
            can_retry,
            user_notified: false,
            recovery_action: Some(recovery_action),
        };

        self.bridge_transactions.insert(&intent_id, &transaction);
        self.failed_transactions.insert(&intent_id, &failed_transaction);

        if can_retry && transaction.retry_count < self.alert_thresholds.max_retry_count {
            self.retry_queue.insert(&intent_id);
        }

        // Update progress to show failure
        self.update_progress_for_failure(&intent_id, &failure_reason);

        env::log_str(&format!(
            "❌ Transaction {} failed: {} (code: {:?})",
            intent_id, failure_reason, failed_transaction.failure_code
        ));
    }

    /// Complete a transaction successfully
    pub fn mark_completed(
        &mut self,
        intent_id: String,
        target_tx_hash: String,
        final_fee: U128,
    ) {
        let mut transaction = self.bridge_transactions.get(&intent_id)
            .expect("Transaction not found");

        transaction.status = BridgeStatus::Completed;
        transaction.target_tx_hash = Some(target_tx_hash.clone());
        transaction.fee_paid = final_fee;
        transaction.updated_at = env::block_timestamp();

        self.bridge_transactions.insert(&intent_id, &transaction);

        // Complete the progress tracker
        self.complete_progress(&intent_id);

        // Remove from retry queue if present
        self.retry_queue.remove(&intent_id);

        env::log_str(&format!(
            "✅ Transaction {} completed successfully (tx: {}, fee: {})",
            intent_id, target_tx_hash, final_fee.0
        ));
    }

    /// Get current progress for a transaction
    pub fn get_progress(&self, intent_id: String) -> Option<ProgressTracker> {
        self.progress_tracking.get(&intent_id).map(|mut tracker| {
            tracker.elapsed_time = env::block_timestamp() - tracker.started_at;
            tracker
        })
    }

    /// Get transaction details
    pub fn get_transaction(&self, intent_id: String) -> Option<BridgeTransaction> {
        self.bridge_transactions.get(&intent_id)
    }

    /// Get failed transaction details
    pub fn get_failed_transaction(&self, intent_id: String) -> Option<FailedTransaction> {
        self.failed_transactions.get(&intent_id)
    }

    /// Process retry queue
    pub fn process_retry_queue(&mut self) -> Vec<String> {
        let mut retried = Vec::new();
        
        for intent_id in self.retry_queue.iter() {
            if let Some(mut failed_tx) = self.failed_transactions.get(&intent_id) {
                if failed_tx.can_retry && failed_tx.retry_count < failed_tx.max_retries {
                    failed_tx.retry_count += 1;
                    self.failed_transactions.insert(&intent_id, &failed_tx);
                    
                    // Update main transaction
                    if let Some(mut transaction) = self.bridge_transactions.get(&intent_id) {
                        transaction.status = BridgeStatus::Retrying;
                        transaction.retry_count += 1;
                        self.bridge_transactions.insert(&intent_id, &transaction);
                    }
                    
                    retried.push(intent_id.clone());
                    env::log_str(&format!("🔄 Retrying transaction {} (attempt {})", intent_id, failed_tx.retry_count));
                }
            }
        }
        
        // Remove processed retries from queue
        for intent_id in &retried {
            self.retry_queue.remove(intent_id);
        }
        
        retried
    }

    /// Get monitoring statistics
    pub fn get_monitoring_stats(&self) -> MonitoringStats {
        let total_transactions = self.bridge_transactions.len();
        let mut completed = 0;
        let mut failed = 0;
        let mut pending = 0;
        let mut total_volume = 0u128;
        let mut total_fees = 0u128;

        for (_, transaction) in self.bridge_transactions.iter() {
            match transaction.status {
                BridgeStatus::Completed => completed += 1,
                BridgeStatus::Failed => failed += 1,
                _ => pending += 1,
            }
            total_volume += transaction.amount.0;
            total_fees += transaction.fee_paid.0;
        }

        let failure_rate = if total_transactions > 0 {
            (failed as f64 / total_transactions as f64) * 100.0
        } else {
            0.0
        };

        MonitoringStats {
            total_transactions,
            completed_transactions: completed,
            failed_transactions: failed,
            pending_transactions: pending,
            failure_rate,
            total_volume: U128(total_volume),
            total_fees_paid: U128(total_fees),
            retry_queue_size: self.retry_queue.len(),
        }
    }

    // Helper methods
    fn initialize_step_details(&self) -> Vec<StepDetail> {
        vec![
            StepDetail {
                step_name: "Signature Verification".to_string(),
                status: StepStatus::Pending,
                started_at: None,
                completed_at: None,
                error_message: None,
                transaction_hash: None,
                retry_count: 0,
            },
            StepDetail {
                step_name: "Bridge Initiation".to_string(),
                status: StepStatus::Pending,
                started_at: None,
                completed_at: None,
                error_message: None,
                transaction_hash: None,
                retry_count: 0,
            },
            StepDetail {
                step_name: "Confirmation Waiting".to_string(),
                status: StepStatus::Pending,
                started_at: None,
                completed_at: None,
                error_message: None,
                transaction_hash: None,
                retry_count: 0,
            },
            StepDetail {
                step_name: "Bridge Processing".to_string(),
                status: StepStatus::Pending,
                started_at: None,
                completed_at: None,
                error_message: None,
                transaction_hash: None,
                retry_count: 0,
            },
            StepDetail {
                step_name: "Settlement".to_string(),
                status: StepStatus::Pending,
                started_at: None,
                completed_at: None,
                error_message: None,
                transaction_hash: None,
                retry_count: 0,
            },
        ]
    }

    fn update_progress_for_status(&mut self, intent_id: &str, status: &BridgeStatus) {
        if let Some(mut tracker) = self.progress_tracking.get(&intent_id.to_string()) {
            let now = env::block_timestamp();
            
            match status {
                BridgeStatus::Initiated => {
                    tracker.current_step = "Bridge Initiation".to_string();
                    tracker.completed_steps = 1;
                    self.update_step_status(&mut tracker, 0, StepStatus::Completed, None);
                    self.update_step_status(&mut tracker, 1, StepStatus::InProgress, Some(now));
                }
                BridgeStatus::Confirming => {
                    tracker.current_step = "Confirmation Waiting".to_string();
                    tracker.completed_steps = 2;
                    self.update_step_status(&mut tracker, 1, StepStatus::Completed, None);
                    self.update_step_status(&mut tracker, 2, StepStatus::InProgress, Some(now));
                }
                BridgeStatus::Bridging => {
                    tracker.current_step = "Bridge Processing".to_string();
                    tracker.completed_steps = 3;
                    self.update_step_status(&mut tracker, 2, StepStatus::Completed, None);
                    self.update_step_status(&mut tracker, 3, StepStatus::InProgress, Some(now));
                }
                BridgeStatus::Completing => {
                    tracker.current_step = "Settlement".to_string();
                    tracker.completed_steps = 4;
                    self.update_step_status(&mut tracker, 3, StepStatus::Completed, None);
                    self.update_step_status(&mut tracker, 4, StepStatus::InProgress, Some(now));
                }
                BridgeStatus::Completed => {
                    tracker.current_step = "Completed".to_string();
                    tracker.completed_steps = 5;
                    self.update_step_status(&mut tracker, 4, StepStatus::Completed, Some(now));
                }
                _ => {}
            }
            
            self.progress_tracking.insert(&intent_id.to_string(), &tracker);
        }
    }

    fn update_step_status(&self, tracker: &mut ProgressTracker, step_index: usize, status: StepStatus, started_at: Option<u64>) {
        if step_index < tracker.step_details.len() {
            tracker.step_details[step_index].status = status.clone();
            
            if let Some(start_time) = started_at {
                tracker.step_details[step_index].started_at = Some(start_time);
            }
            
            if status == StepStatus::Completed {
                tracker.step_details[step_index].completed_at = Some(env::block_timestamp());
            }
        }
    }

    fn update_progress_for_failure(&mut self, intent_id: &str, error_message: &str) {
        if let Some(mut tracker) = self.progress_tracking.get(&intent_id.to_string()) {
            // Find the current active step and mark it as failed
            for step_detail in &mut tracker.step_details {
                if step_detail.status == StepStatus::InProgress {
                    step_detail.status = StepStatus::Failed;
                    step_detail.error_message = Some(error_message.to_string());
                    break;
                }
            }
            
            tracker.current_step = format!("Failed: {}", error_message);
            self.progress_tracking.insert(&intent_id.to_string(), &tracker);
        }
    }

    fn complete_progress(&mut self, intent_id: &str) {
        if let Some(mut tracker) = self.progress_tracking.get(&intent_id.to_string()) {
            tracker.completed_steps = tracker.total_steps;
            tracker.current_step = "Completed Successfully".to_string();
            
            for step_detail in &mut tracker.step_details {
                if step_detail.status == StepStatus::InProgress {
                    step_detail.status = StepStatus::Completed;
                    step_detail.completed_at = Some(env::block_timestamp());
                }
            }
            
            self.progress_tracking.insert(&intent_id.to_string(), &tracker);
        }
    }

    fn determine_recovery_action(&self, failure_code: &FailureCode, retry_count: u32) -> RecoveryAction {
        match failure_code {
            FailureCode::NetworkCongestion | FailureCode::RateLimited => {
                RecoveryAction {
                    action_type: RecoveryType::RetryWithHigherFee,
                    description: "Retry with higher gas fees to bypass congestion".to_string(),
                    estimated_cost: U128(50_000_000), // 0.05 USDC additional fee
                    requires_user_approval: false,
                }
            }
            FailureCode::BridgeTimeout if retry_count < 3 => {
                RecoveryAction {
                    action_type: RecoveryType::Retry,
                    description: "Simple retry as bridge may be temporarily unavailable".to_string(),
                    estimated_cost: U128(0),
                    requires_user_approval: false,
                }
            }
            FailureCode::InsufficientFunds => {
                RecoveryAction {
                    action_type: RecoveryType::ManualIntervention,
                    description: "User needs to add funds for bridge fees".to_string(),
                    estimated_cost: U128(0),
                    requires_user_approval: true,
                }
            }
            FailureCode::InvalidSignature | FailureCode::InvalidRecipient => {
                RecoveryAction {
                    action_type: RecoveryType::Refund,
                    description: "Invalid parameters - refund to user".to_string(),
                    estimated_cost: U128(10_000_000), // 0.01 USDC refund fee
                    requires_user_approval: false,
                }
            }
            _ => {
                RecoveryAction {
                    action_type: RecoveryType::ManualIntervention,
                    description: "Manual review required for this error type".to_string(),
                    estimated_cost: U128(0),
                    requires_user_approval: true,
                }
            }
        }
    }

    // Admin methods
    pub fn toggle_monitoring(&mut self, enabled: bool) {
        assert_eq!(env::predecessor_account_id(), self.owner_id, "Only owner can toggle monitoring");
        self.monitoring_enabled = enabled;
        env::log_str(&format!("Monitoring {}", if enabled { "enabled" } else { "disabled" }));
    }

    pub fn update_alert_thresholds(&mut self, thresholds: AlertThresholds) {
        assert_eq!(env::predecessor_account_id(), self.owner_id, "Only owner can update thresholds");
        self.alert_thresholds = thresholds;
        env::log_str("Alert thresholds updated");
    }
}

/// Monitoring statistics
#[derive(Serialize, Deserialize)]
#[serde(crate = "near_sdk::serde")]
pub struct MonitoringStats {
    pub total_transactions: u64,
    pub completed_transactions: u64,
    pub failed_transactions: u64,
    pub pending_transactions: u64,
    pub failure_rate: f64,
    pub total_volume: U128,
    pub total_fees_paid: U128,
    pub retry_queue_size: u64,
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
    fn test_transaction_tracking() {
        testing_env!(get_context("owner.testnet"));
        
        let mut monitor = CrossChainMonitor::new("owner.testnet".parse().unwrap());

        // Start tracking a transaction
        monitor.start_tracking(
            "intent_123".to_string(),
            1, // Ethereum
            0, // NEAR (represented as 0)
            U128(50_000_000), // 50 USDC
            "user.testnet".parse().unwrap(),
            "0x742d35cc6e8a00dc72b0a9e4a8c52a25c8c12345".to_string(),
            12, // Required confirmations
        );

        // Check initial tracking
        let transaction = monitor.get_transaction("intent_123".to_string()).unwrap();
        assert_eq!(transaction.status, BridgeStatus::Initiated);
        assert_eq!(transaction.confirmations, 0);

        let progress = monitor.get_progress("intent_123".to_string()).unwrap();
        assert_eq!(progress.total_steps, 5);
        assert_eq!(progress.completed_steps, 0);
    }

    #[test]
    fn test_status_updates() {
        testing_env!(get_context("owner.testnet"));
        
        let mut monitor = CrossChainMonitor::new("owner.testnet".parse().unwrap());

        monitor.start_tracking(
            "intent_456".to_string(),
            137, // Polygon
            0,   // NEAR
            U128(25_000_000),
            "user.testnet".parse().unwrap(),
            "0x987654321fedcba987654321fedcba9876543210".to_string(),
            20,
        );

        // Update to confirming status
        monitor.update_status(
            "intent_456".to_string(),
            BridgeStatus::Confirming,
            Some("0xabcdef1234567890".to_string()),
            Some(5),
        );

        let transaction = monitor.get_transaction("intent_456".to_string()).unwrap();
        assert_eq!(transaction.status, BridgeStatus::Confirming);
        assert_eq!(transaction.confirmations, 5);
        assert!(transaction.source_tx_hash.is_some());

        let progress = monitor.get_progress("intent_456".to_string()).unwrap();
        assert_eq!(progress.completed_steps, 2);
        assert_eq!(progress.current_step, "Confirmation Waiting");
    }

    #[test]
    fn test_failure_handling() {
        testing_env!(get_context("owner.testnet"));
        
        let mut monitor = CrossChainMonitor::new("owner.testnet".parse().unwrap());

        monitor.start_tracking(
            "intent_fail".to_string(),
            1, 0, U128(10_000_000),
            "user.testnet".parse().unwrap(),
            "0x123456789".to_string(),
            12,
        );

        // Mark as failed
        monitor.mark_failed(
            "intent_fail".to_string(),
            "Network congestion".to_string(),
            FailureCode::NetworkCongestion,
        );

        let failed_tx = monitor.get_failed_transaction("intent_fail".to_string()).unwrap();
        assert_eq!(failed_tx.failure_code, FailureCode::NetworkCongestion);
        assert!(failed_tx.can_retry);
        assert!(failed_tx.recovery_action.is_some());

        let recovery = failed_tx.recovery_action.unwrap();
        assert_eq!(recovery.action_type, RecoveryType::RetryWithHigherFee);
    }

    #[test]
    fn test_monitoring_stats() {
        testing_env!(get_context("owner.testnet"));
        
        let mut monitor = CrossChainMonitor::new("owner.testnet".parse().unwrap());

        // Add multiple transactions
        for i in 0..5 {
            monitor.start_tracking(
                format!("intent_{}", i),
                1, 0, U128(10_000_000 * (i as u128 + 1)),
                "user.testnet".parse().unwrap(),
                "0x123456789".to_string(),
                12,
            );
            
            if i % 2 == 0 {
                monitor.mark_completed(
                    format!("intent_{}", i),
                    format!("0xcompl{}", i),
                    U128(100_000), // Fee
                );
            } else {
                monitor.mark_failed(
                    format!("intent_{}", i),
                    "Test failure".to_string(),
                    FailureCode::BridgeTimeout,
                );
            }
        }

        let stats = monitor.get_monitoring_stats();
        assert_eq!(stats.total_transactions, 5);
        assert_eq!(stats.completed_transactions, 3); // 0, 2, 4
        assert_eq!(stats.failed_transactions, 2);    // 1, 3
        assert_eq!(stats.failure_rate, 40.0); // 2/5 * 100
    }
}