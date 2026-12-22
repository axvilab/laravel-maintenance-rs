//! The page's own texts go through the framework's translations; the English ones are its keys.

mod support;

use laravel::config::database::ConnectionConfig;
use laravel::testing::prelude::*;
use laravel_maintenance::DownOptions;

use crate::support::on_each_database;

async fn down(app: &Application, message: Option<&str>) -> laravel::Result<()> {
    let options = DownOptions {
        message: message.map(str::to_owned),
        ends_at: Some("2099-01-01T03:00:00Z".parse()?),
        ..DownOptions::default()
    };
    app.scope(async || laravel_maintenance::enable(options).await).await
}

async fn english_reads_as_it_always_did(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("APP_NAME", "Shop")]).await;
    down(&app, None).await?;

    let page = app.get("/").await;
    page.assert_status(503);
    for text in [
        "<html lang=\"en\">",
        "<title>Shop — Maintenance</title>",
        "<h1>Under Maintenance</h1>",
        "We are performing scheduled maintenance. We&#039;ll be back shortly!",
        "                Maintenance in progress\n",
        "<div class=\"countdown-label\">Back online in</div>",
        "<div class=\"countdown-unit\">Hours</div>",
        "<div class=\"countdown-unit\">Minutes</div>",
        "<div class=\"countdown-unit\">Seconds</div>",
        "Shop &bull; Please try again later",
        "&bull; Retry in 60s",
    ] {
        page.assert_see_html(text);
    }
    Ok(())
}

async fn the_applications_language_translates_the_page(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("APP_NAME", "Shop"), ("APP_LOCALE", "es")]).await;
    down(&app, None).await?;

    app.get("/")
        .await
        .assert_see_html("<html lang=\"es\">")
        .assert_see_html("<title>Shop — Mantenimiento</title>")
        .assert_see_html("<h1>En mantenimiento</h1>")
        .assert_see_html("Estamos en mantenimiento. ¡Volvemos pronto!")
        .assert_see_html("Reintenta en 60s")
        .assert_see_html("<div class=\"countdown-unit\">Minutes</div>");
    Ok(())
}

async fn your_own_message_stays_as_you_wrote_it(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("APP_LOCALE", "es")]).await;
    down(&app, Some("Under Maintenance")).await?;

    app.get("/")
        .await
        .assert_see_html("<h1>En mantenimiento</h1>")
        .assert_see_html("                Under Maintenance\n");
    Ok(())
}

on_each_database! {
    english_reads_as_it_always_did => "maintenance_translations_english",
    the_applications_language_translates_the_page => "maintenance_translations_spanish",
    your_own_message_stays_as_you_wrote_it => "maintenance_translations_message",
}
