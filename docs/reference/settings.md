---
title: Settings
summary: Every setting of Laravel Maintenance and its default.
order: 1
---

# Settings

In `.env`:

| Variable | Default | What it does |
|---|---|---|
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

The cookie's `Secure` flag and its domain follow your session settings.

Or in `src/app.rs`:

```rust
Application::configure()
    .with_config(|config, _| {
        let maintenance = config.section_mut::<MaintenanceConfig>();
        maintenance.except = vec!["up".into(), "webhooks/*".into()];
        maintenance.bypass_prefix = "let-me-in".into();
    })
```

## The cache

The state and the addresses are cached, so a request doesn't ask the database. The package's own commands and functions clear the cache at
once.

With several servers use a cache store they share, such as `database` or `redis`. A `memory` store belongs to one server, and the
others notice a change only when `MAINTENANCE_CACHE_TTL` is over.
