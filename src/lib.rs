use near_sdk::borsh::{BorshDeserialize, BorshSerialize};
use near_sdk::near_bindgen;

// Module declarations
pub mod ctf;
pub mod verifier; 
pub mod solver;
pub mod resolver;
pub mod mock_ft;
pub mod smart_wallet;
pub mod cross_chain_monitor;

// Re-export main contracts
pub use ctf::ConditionalTokenFramework;
pub use verifier::PredictionVerifier;
pub use solver::{PredictionSolver, ExecutionResult};
pub use resolver::MarketResolver;
#[cfg(test)]
pub use mock_ft::MockFungibleToken;
pub use smart_wallet::SmartWallet;
pub use cross_chain_monitor::CrossChainMonitor;