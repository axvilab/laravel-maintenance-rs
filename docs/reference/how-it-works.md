---
title: How it works
summary: The order in which Laravel Maintenance decides who passes, and what happens when the database is down.
order: 2
---

# How it works

A middleware looks at every request, before routing. While the application is up, the request passes. While it is down,
the first of these that fits decides:

1. The secret address with a good token: the browser gets its cookie and goes to `/`.
2. A path in `MAINTENANCE_EXCEPT` passes.
3. An address on the list passes.
4. A good token in the cookie or in the header passes.
5. Everyone else gets `503`.

While the application is up, the package leaves `/maintenance/...` alone, so your own routes there work.

## When something fails

The middleware stands before the whole site, so its own trouble must not take the site down.

- **It can't read whether the application is down**, because the database is away or the migrations haven't run: the request
  passes, and the log gets a warning, at most once a minute.
- **It knows the application is down, but can't check a token or an address:** the visitor gets the page. Nobody is let in by
  a fault.

## What is kept

Tokens are kept as SHA-256 hashes. The cookie holds that hash, encrypted with your `APP_KEY`, and never the token itself.
