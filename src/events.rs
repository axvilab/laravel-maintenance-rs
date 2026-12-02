//! Events the package dispatches. Listen to them as to any Laravel Rust event.

use std::fmt;

use laravel::event::Event;
use laravel::time::Timestamp;

/// Maintenance mode was turned on.
#[derive(Debug, Clone, Event)]
pub struct MaintenanceModeEnabled {
    /// The message on the 503 page, if any.
    pub message: Option<String>,
    /// When maintenance mode turns itself off, if it does.
    pub ends_at: Option<Timestamp>,
}

/// Maintenance mode was turned off, by hand or because its end time passed.
#[derive(Debug, Clone, Event)]
pub struct MaintenanceModeDisabled;

/// A request passed through maintenance mode.
#[derive(Debug, Clone, Event)]
pub struct MaintenanceBypassGranted {
    /// What let the request through.
    pub kind: BypassKind,
    /// The IP address, or the name of the token that matched.
    pub value: String,
}

/// What let a request through maintenance mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassKind {
    /// The client's IP address is on the whitelist.
    Ip,
    /// The bypass cookie holds a valid token.
    Cookie,
    /// The bypass header holds a valid token.
    Header,
    /// The client opened the bypass URL with a valid token.
    Url,
}

impl fmt::Display for BypassKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ip => "ip",
            Self::Cookie => "cookie",
            Self::Header => "header",
            Self::Url => "url",
        })
    }
}
