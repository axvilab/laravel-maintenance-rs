---
title: Going down and up
summary: Take the application down with a message, an end time and headers, and bring it back.
order: 1
---

# Going down and up

```shell
laravel maintenance:down --message="We'll be back in 30 minutes"
laravel maintenance:up
laravel maintenance:status
```

Run `maintenance:down` again to change the message or the time while the application is down.

## Until a time

```shell
laravel maintenance:down --ends-at="2026-12-24 03:00:00"
```

The time is in UTC. With a zone it is `2026-12-24T05:00:00+02:00`. The application comes back by itself then, and the page counts
down to it.

## Options

| Option | What it does |
|---|---|
| `--message` | the words on the page and in the JSON |
| `--ends-at` | when maintenance ends by itself |
| `--secret` | adds a token [to get in with](letting-people-in.md) |
| `--token-name` | the name of that token; `bypass` without it |
| `--allow` | lets an IP address in; repeat it for several |
| `--retry` | the `Retry-After` header in seconds; 60 without it |
| `--refresh` | the `Refresh` header: browsers load the page again after so many seconds |

## In a deploy script

```shell
laravel maintenance:down --message="Updating" --secret="$DEPLOY_SECRET"
laravel migrate
laravel maintenance:up
```

The state is in the database, so run it once, on any server.
