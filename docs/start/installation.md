---
title: Installation
summary: Add maintenance mode to a Laravel Rust application and try it.
order: 1
---

# Installation

You need Laravel Rust 0.5 and Rust 1.99 or later.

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

Create its three tables:

```shell
laravel migrate
```

Run the migrations when you deploy, too. Until they have run the site stays up and the log has a warning.

## Try it

```shell
laravel maintenance:down --secret=let-me-in
```

Open the site: it shows the maintenance page. Open `/maintenance/let-me-in`: you are in, for 12 hours in this browser. Then

```shell
laravel maintenance:up
```

## Behind a load balancer

Set up [trusted proxies](https://github.com/laravel/rust-framework/blob/0.x/docs/middleware.md#trusting-proxies) before you
let anyone in by IP address. Otherwise the package sees the balancer's address in place of the visitor's.
