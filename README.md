<p align="center">
  <img src="https://raw.githubusercontent.com/axvilab/laravel-maintenance-rs/main/assets/logo.png" alt="laravel-maintenance" width="128">
</p>

# laravel-maintenance

[![Crates.io](https://img.shields.io/crates/v/laravel-maintenance.svg)](https://crates.io/crates/laravel-maintenance)
[![Docs.rs](https://docs.rs/laravel-maintenance/badge.svg)](https://docs.rs/laravel-maintenance)
[![CI](https://github.com/axvilab/laravel-maintenance-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/axvilab/laravel-maintenance-rs/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Maintenance mode for [Laravel Rust](https://crates.io/crates/laravel-rust). Its state is in your database, so every
server goes down and comes back together, and your team still gets in.

```shell
laravel maintenance:down --message="We'll be back in 30 minutes" --secret=let-me-in
laravel maintenance:up
```

![The maintenance page with a message and a countdown](https://raw.githubusercontent.com/axvilab/laravel-maintenance-rs/main/docs/guide/images/page.png)

## Features

- Let people in by a secret address, a header or an IP address
- Tokens kept as hashes, with names and expiry
- An end time, with a countdown on the page
- A page you can replace, and JSON for clients that ask for it
- The page in your application's language, from its `lang` files
- Paths that stay open, such as health checks and webhooks
- If the package can't read its state, requests pass and the log says why
- SQLite, PostgreSQL, MySQL and MariaDB

## Installation

```toml
[dependencies]
laravel-maintenance = "0.6"
```

Register it in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_maintenance::MaintenanceServiceProvider);
    })
```

```shell
laravel migrate
```

## Documentation

- [Start](https://github.com/axvilab/laravel-maintenance-rs/blob/main/docs/index.md)
- [Going down and up](https://github.com/axvilab/laravel-maintenance-rs/blob/main/docs/guide/going-down.md)
- [Letting people in](https://github.com/axvilab/laravel-maintenance-rs/blob/main/docs/guide/letting-people-in.md)
- [The maintenance page](https://github.com/axvilab/laravel-maintenance-rs/blob/main/docs/guide/page.md)
- [From your code](https://github.com/axvilab/laravel-maintenance-rs/blob/main/docs/guide/from-code.md)
- [Settings](https://github.com/axvilab/laravel-maintenance-rs/blob/main/docs/reference/settings.md)

## Testing

```shell
cargo test
```

runs on SQLite, in memory. For PostgreSQL and MySQL:

```shell
docker compose up -d
MAINTENANCE_TEST_POSTGRES_URL=postgres://postgres:secret@127.0.0.1:55432/postgres \
MAINTENANCE_TEST_MYSQL_URL=mysql://root:secret@127.0.0.1:53306/maintenance \
    cargo test --features postgres,mysql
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
