//! Database-driven maintenance mode for [Laravel Rust](https://crates.io/crates/laravel-rust).
//!
//! Register the provider in `src/app.rs` and run `laravel migrate`:
//!
//! ```no_run
//! use laravel::Application;
//!
//! # let _ =
//! Application::configure().with_providers(|providers| {
//!     providers.add(laravel_maintenance::MaintenanceServiceProvider);
//! })
//! # ;
//! ```
//!
//! Then `laravel maintenance:down --secret=let-me-in` takes the application down for everyone
//! except the clients that open `/maintenance/let-me-in`. The state lives in the database, so
//! every server sees it. The
//! [documentation](https://github.com/axvilab/laravel-maintenance-rs/blob/main/docs/index.md) has
//! the commands, the ways in and the settings.

mod commands;
mod config;
pub mod events;
mod maintenance;
mod middleware;
pub mod models;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

pub use crate::commands::{IpAction, TokenAction};
pub use crate::config::MaintenanceConfig;
pub use crate::maintenance::{
    DownOptions, Downtime, Status, add_ip, add_token, disable, downtime, enable, find_token, flush_cache, hash_token,
    is_down, is_ip_allowed, is_token_allowed, remove_ip, revoke_token, status,
};
pub use crate::middleware::check_maintenance_mode;

/// Adds the package's settings, migrations, 503 view, commands, and the global
/// [`check_maintenance_mode`] middleware.
pub struct MaintenanceServiceProvider;

laravel::db::migrations!(fn migrations = "database/migrations");

impl ServiceProvider for MaintenanceServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
        app.migrations().add(migrations());
        app.views().namespace("maintenance", laravel::embed!("resources/views"));
        app.middleware().append(check_maintenance_mode);
    }
}
