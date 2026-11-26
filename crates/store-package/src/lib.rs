use std::fmt;

use store_core::InstalledApplication;
use thiserror::Error;

/// An operation requested from the native package backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageOperation {
    Install { package_id: String },
    Remove { package_id: String },
    Update { package_id: String },
}

/// Lifecycle state of a package transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionState {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// A transaction reported by a package backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageTransaction {
    pub id: String,
    pub operation: PackageOperation,
    pub state: TransactionState,
}

/// Errors returned by the package backend abstraction.
#[derive(Debug, Error)]
pub enum PackageManagerError {
    #[error("Package not found: {0}")]
    PackageNotFound(String),

    #[error("Package operation is not supported: {0}")]
    UnsupportedOperation(String),

    #[error("Package backend is unavailable: {0}")]
    BackendUnavailable(String),

    #[error("Package transaction failed: {0}")]
    TransactionFailed(String),

    #[error("Package manager error: {0}")]
    Other(String),
}

/// Backend contract for native RPM package management.
///
/// Implementations are responsible for repository metadata, signature
/// verification, dependency resolution, and safe transaction execution.
/// The App Store UI must not perform privileged package operations itself.
pub trait PackageBackend: fmt::Debug + Send + Sync {
    /// Return the applications currently installed on the system.
    fn list_installed(&self) -> Result<Vec<InstalledApplication>, PackageManagerError>;

    /// Install a package by its native package identifier.
    fn install(&self, package_id: &str) -> Result<PackageTransaction, PackageManagerError>;

    /// Remove a package by its native package identifier.
    fn remove(&self, package_id: &str) -> Result<PackageTransaction, PackageManagerError>;

    /// Refresh repository metadata.
    fn refresh_repositories(&self) -> Result<(), PackageManagerError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_records_operation_and_state() {
        let transaction = PackageTransaction {
            id: "transaction-001".into(),
            operation: PackageOperation::Install {
                package_id: "example-app".into(),
            },
            state: TransactionState::Pending,
        };

        assert_eq!(transaction.state, TransactionState::Pending);
        assert_eq!(
            transaction.operation,
            PackageOperation::Install {
                package_id: "example-app".into()
            }
        );
    }

    #[test]
    fn transaction_states_cover_terminal_and_active_states() {
        assert_ne!(TransactionState::Pending, TransactionState::Completed);
        assert_ne!(TransactionState::Running, TransactionState::Failed);
        assert_ne!(TransactionState::Cancelled, TransactionState::Completed);
    }
}
