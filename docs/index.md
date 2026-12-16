---
title: Laravel Maintenance
summary: Maintenance mode for Laravel Rust that every server sees at once and your team can pass.
order: 1
---

# Laravel Maintenance

Take a Laravel Rust application down for visitors, and keep it open for your team:

```shell
laravel maintenance:down --message="We'll be back in 30 minutes" --secret=let-me-in
```

Visitors see a page with your message. You open `/maintenance/let-me-in` and work as usual.

```shell
laravel maintenance:up
```

## What it does

- Keeps its state in the database, so every server behind a load balancer goes down and comes back together.
- Lets people in [by a secret address, a header or an IP address](guide/letting-people-in.md).
- Ends by itself [at the time you set](guide/going-down.md#until-a-time), with a countdown on the page.
- Shows [a page you can replace](guide/page.md), or JSON to clients that ask for it.
- Leaves health checks and webhooks [open](guide/open-paths.md).
- Never takes the site down by its own fault: if it can't read its state, [requests pass](reference/how-it-works.md).

It works on SQLite, PostgreSQL, MySQL and MariaDB.

Next: [install it](start/installation.md).
