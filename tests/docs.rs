//! The Rust code of the README and of the pages in `docs/` is code of this file, so a page can't
//! show what doesn't compile. `// …` on a page stands for what it leaves out.

#![allow(clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use laravel::config::database::ConnectionConfig;
use laravel::event::{Event, listener};
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use laravel_maintenance::events::MaintenanceModeEnabled;
use laravel_maintenance::{DownOptions, MaintenanceConfig};

fn install() -> ApplicationBuilder {
    Application::configure().with_providers(|providers| {
        providers.add(laravel_maintenance::MaintenanceServiceProvider);
    })
}

#[allow(dead_code)]
fn settings() -> ApplicationBuilder {
    Application::configure().with_config(|config, _| {
        let maintenance = config.section_mut::<MaintenanceConfig>();
        maintenance.except = vec!["up".into(), "webhooks/*".into()];
        maintenance.bypass_prefix = "let-me-in".into();
    })
}

#[listener]
pub async fn notify_the_team(event: Event<MaintenanceModeEnabled>) -> laravel::Result<()> {
    let message = event.message.as_deref().unwrap_or("The site is down");
    assert_eq!(message, "Deploying v2.0");
    Ok(())
}

#[tokio::test]
async fn from_code() -> laravel::Result<()> {
    let mut connection = ConnectionConfig::new("sqlite::memory:");
    connection.max_connections = 1;
    let app = install()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(move |config, _| {
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .create();
    app.command("migrate").await.assert_successful();
    app.scope(async || {
        laravel_maintenance::enable(DownOptions {
            message: Some("Deploying v2.0".into()),
            retry_after: 120,
            ends_at: Some(laravel::now().plus(30.minutes()).timestamp()),
            ..DownOptions::default()
        })
        .await?;

        let office = "192.168.1.1".parse()?;
        laravel_maintenance::add_ip(office, Some("Office".into()), None).await?;
        laravel_maintenance::add_token("deploy", "my-secret", None).await?;
        let allowed = laravel_maintenance::is_token_allowed("my-secret").await?;

        let down = laravel_maintenance::is_down().await?;
        let downtime = laravel_maintenance::downtime().await?;
        let status = laravel_maintenance::status().await?;
        assert!(allowed && down && downtime.is_some());
        drop(status);

        laravel_maintenance::remove_ip(office).await?;
        laravel_maintenance::revoke_token("deploy").await?;
        laravel_maintenance::flush_cache().await?;
        laravel_maintenance::disable().await?;
        assert!(!laravel_maintenance::is_down().await?);
        Ok(())
    })
    .await
}

#[test]
fn every_setting_is_on_its_page() {
    let names = |text: &str| -> BTreeSet<String> {
        text.split(|letter: char| !(letter.is_ascii_uppercase() || letter == '_'))
            .filter(|word| word.starts_with("MAINTENANCE_"))
            .map(str::to_owned)
            .collect()
    };
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference/settings.md");

    assert_eq!(names(&read(&page)), names(include_str!("../src/config.rs")));
}

#[test]
fn the_code_of_the_pages_is_here() {
    let here = squeeze(include_str!("docs.rs"));
    let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    let missing: Vec<_> = pages()
        .iter()
        .chain([&readme])
        .flat_map(|page| blocks(page, "rust").into_iter().map(move |block| (page, block)))
        .filter(|(_, block)| {
            let mut statements = block.split("// …").flat_map(|piece| piece.split(";\n"));
            statements.any(|statement| !here.contains(&squeeze(statement)))
        })
        .map(|(page, block)| format!("{}:\n{block}", page.display()))
        .collect();

    assert!(
        missing.is_empty(),
        "code that isn't in tests/docs.rs:\n\n{}",
        missing.join("\n\n")
    );
}

#[test]
fn links_lead_to_pages() {
    for page in pages() {
        let text = read(&page);
        for link in text
            .split("](")
            .skip(1)
            .filter_map(|rest| rest.split_once(')'))
            .map(|(link, _)| link)
        {
            let file = link.split('#').next().unwrap_or_default();
            if file.is_empty() || link.starts_with("http") {
                continue;
            }
            let target = page.with_file_name(file);
            assert!(target.exists(), "{} links to {link}", page.display());
        }
    }
}

fn pages() -> Vec<PathBuf> {
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("docs")];
    let mut pages = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("a folder of docs") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "md") {
                pages.push(path);
            }
        }
    }
    pages
}

fn read(page: &Path) -> String {
    fs::read_to_string(page).expect("a page")
}

fn blocks(page: &Path, language: &str) -> Vec<String> {
    read(page)
        .split(&format!("```{language}\n"))
        .skip(1)
        .filter_map(|rest| rest.split_once("```"))
        .map(|(block, _)| block.to_owned())
        .collect()
}

/// A page may break lines where this file doesn't, and rustfmt adds commas at their ends.
fn squeeze(code: &str) -> String {
    let code: String = code.split_whitespace().collect();
    code.replace(",)", ")")
}
