# Changelog

All notable changes to this package are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the package follows
[Semantic Versioning](https://semver.org/).

## [0.7.0] - 2026-12-27

### Changed

- Laravel Rust 0.7 is required.

## [0.6.0] - 2026-12-22

### Added

- The maintenance page is translated by the application's `lang` files, with the English texts as the keys, and says its
  language in `<html lang>`.

### Changed

- Laravel Rust 0.5 is required.

## [0.5.1] - 2026-12-17

### Changed

- The documentation is in pages, in `docs/`, and the README is a short start. A test checks the code
  they show.

## [0.5.0] - 2026-12-16

### Changed

- Requires Laravel Rust 0.4. Applications on 0.3 stay on laravel-maintenance 0.4.

## [0.4.0] - 2026-12-09

### Changed

- Requires Laravel Rust 0.3. Applications on 0.2 stay on laravel-maintenance 0.3.

## [0.3.0] - 2026-12-04

### Changed

- Requires `laravel-rust` 0.2. Applications on 0.1 stay on laravel-maintenance 0.2.

## [0.2.2] - 2026-12-02

### Fixed

- The middleware fails open: when it can't read the maintenance state, such as before the
  package's migrations ran or while the database is down, it lets requests through and logs a
  warning (at most once a minute per process), instead of failing every request with a 500.
- While the application is down, a bypass check that fails counts as no bypass and the request
  gets the 503 page instead of a 500. A failing `MaintenanceBypassGranted` listener or a failure
  to record a token's use no longer stops a request that may pass.

## [0.2.1] - 2026-12-02

### Changed

- Licensed under MIT or Apache-2.0, at your option, as is usual for Rust crates (was MIT only).

## [0.2.0] - 2026-12-02

### Changed

- Bypass tokens are stored as SHA-256 hashes in a `token_hash` column. A new migration renames
  the column and hashes the tokens 0.1.0 stored. `maintenance:token add` prints a new token's
  value once; `list` and `maintenance:status` no longer show values.
- The bypass cookie holds the token's hash, encrypted with the application's key, instead of the
  token. Cookies set by 0.1.0 stop working: open the bypass URL again.
- The bypass URL works only while the application is down; otherwise the request goes to the
  application, so its own routes under the prefix keep working.
- `MaintenanceBypassGranted::value` is the token's name for cookie, header, and URL bypasses, no
  longer the token.

### Added

- `is_token_allowed` and `hash_token`.
- Active tokens are cached like the IP whitelist, and expiry is checked on every request, also
  for cached entries.
- `last_used_at` is written at most once a minute per token while the cache is on.

## [0.1.0] - 2026-12-02

First release: the features of the PHP package
[axvi/laravel-maintenance](https://github.com/axvilab/laravel-maintenance) for Laravel Rust.

### Added

- `MaintenanceServiceProvider`: settings, migrations, the 503 view, the commands, and the global
  `check_maintenance_mode` middleware.
- Database-driven state in three tables: `maintenance_settings`, `maintenance_ips`,
  `maintenance_tokens`, with their models.
- Bypass by IP whitelist (optional label and expiry), by named token in a cookie or a header, and
  by the secret URL `GET /maintenance/{token}`, which sets the cookie.
- Scheduled end: maintenance mode turns itself off after `ends_at`.
- 503 page with a countdown, replaceable from the application; JSON 503 for clients that want
  JSON; `Retry-After` and `Refresh` headers.
- Paths that are never blocked (`MAINTENANCE_EXCEPT`).
- Cache of the state and the IP whitelist, forgotten on every change.
- Commands: `maintenance:down`, `maintenance:up`, `maintenance:status`, `maintenance:ip`,
  `maintenance:token`.
- Functions: `is_down`, `downtime`, `enable`, `disable`, `add_ip`, `remove_ip`, `is_ip_allowed`,
  `add_token`, `revoke_token`, `find_token`, `status`, `flush_cache`.
- Events: `MaintenanceModeEnabled`, `MaintenanceModeDisabled`, `MaintenanceBypassGranted`.
- Tests on SQLite, PostgreSQL, and MySQL.

[0.3.0]: https://github.com/axvilab/laravel-maintenance-rs/releases/tag/v0.3.0
[0.2.2]: https://github.com/axvilab/laravel-maintenance-rs/releases/tag/v0.2.2
[0.2.1]: https://github.com/axvilab/laravel-maintenance-rs/releases/tag/v0.2.1
[0.2.0]: https://github.com/axvilab/laravel-maintenance-rs/releases/tag/v0.2.0
[0.1.0]: https://github.com/axvilab/laravel-maintenance-rs/releases/tag/v0.1.0
