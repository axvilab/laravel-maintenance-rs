//! The package's tables, as Laravel Rust models.

use laravel::db::Condition;
use laravel::model::model;
use laravel::time::Timestamp;

/// The single row that holds the maintenance state.
#[model]
pub struct MaintenanceSetting {
    pub id: i64,
    #[default]
    pub is_active: bool,
    pub message: Option<String>,
    #[default]
    pub retry_after: i32,
    pub refresh_after: Option<i32>,
    pub ends_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl MaintenanceSetting {
    /// The key of the single settings row.
    pub const ID: i64 = 1;
}

/// An IP address that passes through maintenance mode.
#[model]
pub struct MaintenanceIp {
    pub id: i64,
    pub ip: String,
    pub label: Option<String>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl MaintenanceIp {
    /// IPs that haven't expired.
    #[must_use]
    pub fn is_active() -> Condition {
        MaintenanceIp::expires_at.is_null() | MaintenanceIp::expires_at.is_future()
    }
}

/// A named token that passes through maintenance mode in a cookie, a header, or the bypass URL.
#[model]
pub struct MaintenanceToken {
    pub id: i64,
    pub name: String,
    /// The token's SHA-256 hash, in hex. See [`crate::hash_token`].
    pub token_hash: String,
    pub expires_at: Option<Timestamp>,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl MaintenanceToken {
    /// Tokens that haven't expired.
    #[must_use]
    pub fn is_active() -> Condition {
        MaintenanceToken::expires_at.is_null() | MaintenanceToken::expires_at.is_future()
    }
}
