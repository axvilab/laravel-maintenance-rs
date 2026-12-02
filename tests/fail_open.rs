//! On its own binary: the middleware logs its warning at most once a minute per process, so a
//! test that reads the log must be the only one that makes it warn.

mod support;

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use laravel::config::database::ConnectionConfig;
use laravel::testing::prelude::*;
use tracing::field::{Field, Visit};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::{Layer, Registry};

/// Every warning logged while it's installed, with its fields.
#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<String>>>);

impl<S: tracing::Subscriber> Layer<S> for Warnings {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        if *event.metadata().level() != tracing::Level::WARN {
            return;
        }
        let mut line = String::new();
        event.record(&mut LineVisitor(&mut line));
        self.0.lock().unwrap().push(line);
    }
}

struct LineVisitor<'a>(&'a mut String);

impl Visit for LineVisitor<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let _ = write!(self.0, "{}={value:?} ", field.name());
    }
}

#[tokio::test]
async fn without_its_tables_the_site_stays_up_and_logs_a_warning() {
    let warnings = Warnings::default();
    let _guard = tracing::subscriber::set_default(Registry::default().with(warnings.clone()));

    let mut connection = ConnectionConfig::new("sqlite::memory:");
    connection.max_connections = 1;
    let app = support::unmigrated_app(connection, &[]);

    app.get("/").await.assert_ok().assert_see("home");
    app.get("/").await.assert_ok();

    let warnings = warnings.0.lock().unwrap();
    let ours: Vec<_> = warnings
        .iter()
        .filter(|line| line.contains("laravel-maintenance"))
        .collect();
    assert_eq!(ours.len(), 1, "one warning, not one per request: {warnings:?}");
    assert!(ours[0].contains("Can't read the maintenance state"), "{ours:?}");
    assert!(
        ours[0].contains("maintenance_settings"),
        "the error names the table: {ours:?}"
    );
}
