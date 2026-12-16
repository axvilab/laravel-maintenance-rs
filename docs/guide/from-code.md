---
title: From your code
summary: Turn maintenance on and off, manage tokens and addresses, and listen for changes in Rust.
order: 5
---

# From your code

Everything the commands do is a function:

```rust
laravel_maintenance::enable(DownOptions {
    message: Some("Deploying v2.0".into()),
    retry_after: 120,
    ends_at: Some(laravel::now().plus(30.minutes()).timestamp()),
    ..DownOptions::default()
})
.await?;
laravel_maintenance::disable().await?;
```

```rust
let down = laravel_maintenance::is_down().await?;
let downtime = laravel_maintenance::downtime().await?;
let status = laravel_maintenance::status().await?;
```

`downtime` is what the page says, or `None` while the application is up. `status` also has the addresses and the tokens.

## Addresses and tokens

```rust
let office = "192.168.1.1".parse()?;
laravel_maintenance::add_ip(office, Some("Office".into()), None).await?;
laravel_maintenance::remove_ip(office).await?;

laravel_maintenance::add_token("deploy", "my-secret", None).await?;
let allowed = laravel_maintenance::is_token_allowed("my-secret").await?;
laravel_maintenance::revoke_token("deploy").await?;
```

The last argument of `add_ip` and `add_token` is when it expires.

## Events

```rust
#[listener]
pub async fn notify_the_team(event: Event<MaintenanceModeEnabled>) -> laravel::Result<()> {
    let message = event.message.as_deref().unwrap_or("The site is down");
    // …
    Ok(())
}
```

| Event | When | What it carries |
|---|---|---|
| `MaintenanceModeEnabled` | the application went down | `message`, `ends_at` |
| `MaintenanceModeDisabled` | it came back, by hand or at its time | |
| `MaintenanceBypassGranted` | somebody was let in | `kind`: `Ip`, `Cookie`, `Header` or `Url`; `value`: the address or the token's name |

They are in `laravel_maintenance::events`.

## The tables

They are models too, in `laravel_maintenance::models`. If you change them yourself, tell the package to forget what it remembers:

```rust
laravel_maintenance::flush_cache().await?;
```
