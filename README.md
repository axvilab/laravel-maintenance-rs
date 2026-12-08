# laravel-maintenance

[![Crates.io](https://img.shields.io/crates/v/laravel-maintenance.svg)](https://crates.io/crates/laravel-maintenance)
[![Docs.rs](https://docs.rs/laravel-maintenance/badge.svg)](https://docs.rs/laravel-maintenance)
[![CI](https://github.com/axvilab/laravel-maintenance-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/axvilab/laravel-maintenance-rs/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Maintenance mode for [Laravel Rust](https://crates.io/crates/laravel-rust) applications. The state
lives in your database, so every server behind a load balancer goes down and comes back together.
While the application is down, your team still gets in: by IP address, by a token in a cookie or
a header, or through a secret URL. Everyone else sees a 503 page with a countdown, or a JSON
error if they asked for JSON.

- [Features](#features)
- [Installation](#installation)
- [Usage](#usage)
- [Bypassing maintenance mode](#bypassing-maintenance-mode)
- [Excluding paths](#excluding-paths)
- [Configuration](#configuration)
- [The 503 page](#the-503-page)
- [Caching](#caching)
- [Using it from code](#using-it-from-code)
- [Events](#events)
- [How it works](#how-it-works)
- [Testing](#testing)

## Features

- IP whitelist, each address with an optional label and expiry
- Named bypass tokens: a cookie for browsers, a header for APIs, a secret URL that sets the cookie
- Tokens are stored as SHA-256 hashes, and the cookie holds neither the token nor its hash in
  the clear
- Scheduled end: maintenance mode turns itself off at `--ends-at`
- A 503 page with a countdown to the end, which you can replace with your own
- JSON 503 for clients that want JSON
- `Retry-After` and `Refresh` headers
- Paths that are never blocked, such as health checks and webhooks
- The state, the IP whitelist, and the tokens are cached, so a request doesn't query the database
- `maintenance:*` commands for the whole workflow
- Events: `MaintenanceModeEnabled`, `MaintenanceModeDisabled`, `MaintenanceBypassGranted`
- Tested on SQLite, PostgreSQL, and MySQL

## Installation

```toml
[dependencies]
laravel-maintenance = "0.4"
```

The package uses the database driver your application enables on `laravel-rust`: SQLite,
PostgreSQL, MySQL, or MariaDB. It needs Rust 1.99 or later, like Laravel Rust itself.

Register the service provider in `src/app.rs`:

```rust
use laravel::Application;

Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_maintenance::MaintenanceServiceProvider);
    })
```

The provider adds the package's migrations, so create its three tables with:

```shell
laravel migrate
```

Run the migrations when you deploy. If you forget, the site stays up: the middleware can't read
the maintenance state, so it lets every request through and logs a warning (see
[Failing open](#failing-open)).

## Usage

### Taking the application down

```shell
# Down for everyone
laravel maintenance:down

# With a message, a whitelisted IP, a bypass token, and an end time
laravel maintenance:down \
    --message="We'll be back in 30 minutes" \
    --allow=192.168.1.1 \
    --secret=let-me-in \
    --ends-at="2026-12-24 03:00:00"
```

| Option | Meaning |
| --- | --- |
| `--message` | The message on the 503 page and in the JSON response |
| `--retry` | The `Retry-After` header, in seconds (default 60) |
| `--refresh` | The `Refresh` header, in seconds: browsers reload the page after it |
| `--allow` | An IP address to whitelist; repeat it for several |
| `--secret` | A bypass token to add |
| `--token-name` | The name of that token (default `bypass`) |
| `--ends-at` | When maintenance mode ends by itself: `2026-12-24 03:00:00` (UTC) or `2026-12-24T05:00:00+02:00` |

Running `maintenance:down` again while the application is down replaces the message, headers,
and end time.

### Bringing it back up

```shell
laravel maintenance:up
```

### Checking the status

```shell
laravel maintenance:status
```

It prints the state, the whitelisted IPs, and the bypass tokens.

### Managing IP addresses

```shell
laravel maintenance:ip add 192.168.1.50 --label="Dev machine"
laravel maintenance:ip add 10.0.0.1 --expires-at="2026-12-24 00:00:00"
laravel maintenance:ip remove 192.168.1.50
laravel maintenance:ip list
```

Adding an address that is already on the list updates its label and expiry.

### Managing tokens

```shell
# A token with a random UUID as its value
laravel maintenance:token add dev

# A token with a value of your own
laravel maintenance:token add dev let-me-in

# A token that expires
laravel maintenance:token add contractor --expires-at="2026-12-24 00:00:00"

laravel maintenance:token revoke dev
laravel maintenance:token list
```

Adding a token under a name that exists replaces its value and expiry.

Only a SHA-256 hash of each token is stored, so `add` prints the value once and nothing can show
it again: copy it when you add it. `list` and `maintenance:status` show the names, expiry, and
when each token was last used.

IPs and tokens stay in the database after `maintenance:up`, ready for the next maintenance.

## Bypassing maintenance mode

**The secret URL (browsers).** While the application is down, open
`https://your-app.com/maintenance/{token}`. The package checks the token, sets a bypass cookie for
12 hours, and redirects to `/`. An unknown token gets a 404. While the application is up, the
package leaves these URLs alone, so your own routes under `/maintenance/` keep working. Change the
prefix with `MAINTENANCE_BYPASS_PREFIX`, or turn the URL off with `MAINTENANCE_BYPASS_ROUTE=false`.

The cookie holds the token's hash, encrypted with your `APP_KEY`, so it never carries the token
itself. Revoking the token ends every cookie made from it.

**The header (APIs).** Send the token in a header:

```http
X-Maintenance-Token: let-me-in
```

Change the header's name with `MAINTENANCE_HEADER`.

**The IP whitelist.** Requests from a whitelisted address pass. Behind a load balancer, make sure
[trusted proxies](https://github.com/laravel/rust-framework/blob/0.x/docs/middleware.md#trusting-proxies)
are set up, so the package sees the client's address and not the balancer's.

The bypass cookie is `SameSite=Lax` by default. Keep it that way if your users sign in through an
external identity provider: with `Strict`, the browser withholds the cookie when the provider
redirects back, so the user lands on your callback URL without it and gets the 503 page.

## Excluding paths

Some paths should work during maintenance, such as health checks and webhooks. List them in
`MAINTENANCE_EXCEPT`, separated by commas. A `*` is a wildcard:

```ini
MAINTENANCE_EXCEPT=up,api/health,webhooks/*
```

## Configuration

Every setting has an environment variable:

| Variable | Default | Meaning |
| --- | --- | --- |
| `MAINTENANCE_CACHE` | `true` | Cache the state and the IP whitelist |
| `MAINTENANCE_CACHE_STORE` | the default store | The cache store to use |
| `MAINTENANCE_CACHE_TTL` | `60` | How long the cache lives, in seconds |
| `MAINTENANCE_EXCEPT` | none | Paths that are never blocked, separated by commas |
| `MAINTENANCE_BYPASS_ROUTE` | `true` | Whether the secret URL works |
| `MAINTENANCE_BYPASS_PREFIX` | `maintenance` | The first segment of the secret URL |
| `MAINTENANCE_COOKIE` | `laravel_maintenance` | The name of the bypass cookie |
| `MAINTENANCE_COOKIE_LIFETIME` | `720` | How long the bypass cookie lives, in minutes |
| `MAINTENANCE_COOKIE_SAME_SITE` | `lax` | `lax`, `strict`, or `none` |
| `MAINTENANCE_HEADER` | `X-Maintenance-Token` | The header that carries a token |
| `MAINTENANCE_VIEW` | `maintenance::503` | The view of the 503 page |

You may also change the settings in `src/app.rs`, which runs after the environment is read:

```rust
use laravel_maintenance::MaintenanceConfig;

Application::configure()
    .with_config(|config, _| {
        let maintenance = config.section_mut::<MaintenanceConfig>();
        maintenance.except = vec!["up".into(), "webhooks/*".into()];
        maintenance.bypass_prefix = "let-me-in".into();
    })
```

The bypass cookie's `Secure` flag and domain follow your session settings, like every other
cookie Laravel sends.

## The 503 page

The package's page shows your message and, when maintenance has an end time, a countdown that
reloads the page when it reaches zero. To change it, copy
[`resources/views/503.html`](resources/views/503.html) to
`resources/views/vendor/maintenance/503.html` in your application and edit it. The view receives
`app_name`, `message`, `retry_after`, and `ends_at` (RFC 3339 in UTC, or none). To use a view of
your own instead, set `MAINTENANCE_VIEW`.

The page is rendered with your application's template engine, so it needs Laravel Rust's
`minijinja` feature, which applications have by default.

Clients that want JSON get:

```json
{ "message": "We'll be back in 30 minutes" }
```

## Caching

To keep the database out of every request, the package caches the maintenance state and the IP
whitelist for `MAINTENANCE_CACHE_TTL` seconds. Every change made through the package's commands or
functions forgets the cache at once.

The default cache store of a new application is `database`, which every server shares. If yours
is `memory`, each server has a cache of its own, and a server that didn't run the command may lag
for up to the TTL. Point `MAINTENANCE_CACHE_STORE` at a shared store, such as `database` or
`redis`, to avoid that.

## Using it from code

```rust
use laravel::time::{Dates, ToSpan};
use laravel_maintenance::DownOptions;

// Is the application down?
laravel_maintenance::is_down().await?;

// What the 503 response says, or `None` while the application is up
let downtime = laravel_maintenance::downtime().await?;

// Down and up
laravel_maintenance::enable(DownOptions {
    message: Some("Deploying v2.0".into()),
    retry_after: 120,
    ends_at: Some(laravel::now().plus(30.minutes()).timestamp()),
    ..DownOptions::default()
})
.await?;
laravel_maintenance::disable().await?;

// IP addresses
let office = "192.168.1.1".parse()?;
laravel_maintenance::add_ip(office, Some("Office".into()), None).await?;
laravel_maintenance::remove_ip(office).await?;

// Tokens
laravel_maintenance::add_token("deploy", "my-secret", None).await?;
laravel_maintenance::is_token_allowed("my-secret").await?;
laravel_maintenance::revoke_token("deploy").await?;

// Everything the package stores
let status = laravel_maintenance::status().await?;

// After changing the tables directly
laravel_maintenance::flush_cache().await?;
```

The tables are models too: `laravel_maintenance::models::{MaintenanceSetting, MaintenanceIp,
MaintenanceToken}`.

## Events

| Event | Fields |
| --- | --- |
| `MaintenanceModeEnabled` | `message: Option<String>`, `ends_at: Option<Timestamp>` |
| `MaintenanceModeDisabled` | none |
| `MaintenanceBypassGranted` | `kind: BypassKind` (`Ip`, `Cookie`, `Header`, `Url`), `value: String`: the IP address, or the name of the token |

`MaintenanceModeDisabled` is also dispatched when the end time passes and maintenance mode turns
itself off.

```rust
use laravel::event::{Event, listener};
use laravel_maintenance::events::MaintenanceModeEnabled;

#[listener]
pub async fn notify_the_team(event: Event<MaintenanceModeEnabled>) -> laravel::Result<()> {
    // Post to Slack, page the on-call engineer, ...
    Ok(())
}
```

## How it works

The provider appends `check_maintenance_mode` to the global middleware, so it runs on every
request, before routing and before the `web` group starts the session. For each request it:

1. Lets the request through when the application is up.
2. Serves the secret URL, `GET /maintenance/{token}`, if that's what was asked for.
3. Lets through paths listed in `MAINTENANCE_EXCEPT`.
4. Lets through whitelisted IP addresses.
5. Lets through requests with a valid token in the bypass cookie.
6. Lets through requests with a valid token in the bypass header.
7. Answers everything else with a 503: JSON when the client wants JSON, the 503 page otherwise.

### Failing open

The middleware runs on every request of the site, so it doesn't let its own trouble take the
site down. When it can't read the maintenance state, such as before its migrations ran or while
the database is down, it lets the request through and logs a warning. It logs at most once a
minute per process, so an outage doesn't flood the log.

Once it knows the application is down, a bypass check that fails, such as reading the IP
whitelist, counts as no bypass: the request gets the 503 page. A failing event listener or a
failure to record a token's use doesn't stop a request that may pass.

A token that lets a request through is marked as used, which `maintenance:token list` shows. With
the cache on, that's written at most once a minute per token, so a busy client doesn't write to
the database on every request.

## Testing

Tests run in Docker, nothing is installed on the host. SQLite runs in memory:

```shell
docker run --rm -v "$PWD":/app -w /app rust:1.99 cargo test
```

PostgreSQL and MySQL run from `docker-compose.yml`:

```shell
docker compose up -d
docker run --rm --network host -v "$PWD":/app -w /app \
    -e MAINTENANCE_TEST_POSTGRES_URL=postgres://postgres:secret@127.0.0.1:55432/postgres \
    -e MAINTENANCE_TEST_MYSQL_URL=mysql://root:secret@127.0.0.1:53306/maintenance \
    rust:1.99 cargo test --features postgres,mysql
```

## Support

If laravel-maintenance saves you time, you can support its development by getting one of my books. They're about Rust and Laravel Rust, written for Laravel developers: [axvi.dev/books](https://axvi.dev/books).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
