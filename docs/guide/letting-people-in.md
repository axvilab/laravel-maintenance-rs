---
title: Letting people in
summary: Let your team, an API or an office pass maintenance mode by a secret address, a header or an IP address.
order: 2
---

# Letting people in

## A secret address, for browsers

```shell
laravel maintenance:token add dev
```

It prints a token. Open `/maintenance/` with the token after it, and this browser is let in for 12 hours.

Only a hash of the token is kept, so it can't be shown again: copy it at once. You can also choose it yourself, or let it
expire:

```shell
laravel maintenance:token add dev let-me-in
laravel maintenance:token add contractor --expires-at="2026-12-24 00:00:00"
```

`maintenance:token list` shows the names and when each was last used. `maintenance:token revoke dev` ends a token, and every browser let
in by it is out.

## A header, for an API

```http
X-Maintenance-Token: let-me-in
```

The same tokens work here.

## An IP address, for an office

```shell
laravel maintenance:ip add 192.168.1.50 --label="Office"
laravel maintenance:ip add 10.0.0.1 --expires-at="2026-12-24 00:00:00"
laravel maintenance:ip remove 192.168.1.50
laravel maintenance:ip list
```

Behind a load balancer this needs [trusted proxies](../start/installation.md#behind-a-load-balancer).

## They stay

Tokens and addresses are still there after `maintenance:up`, ready for the next time.

## Signing in through another site

The cookie is `SameSite=Lax`. Keep it so if your users sign in with Google or another provider. With `strict` the browser holds the
cookie back when the provider sends the user home, and they land on the maintenance page.
