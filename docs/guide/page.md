---
title: The maintenance page
summary: What visitors see during maintenance, how to replace the page and what JSON clients get.
order: 3
---

# The maintenance page

![The page with the message and a countdown](images/page.png)

It shows your message. With an end time it counts down and loads itself again at zero.

## Your own page

Copy [`resources/views/503.html`](https://github.com/axvilab/laravel-maintenance-rs/blob/main/resources/views/503.html) to
`resources/views/vendor/maintenance/503.html` in your application, and change it. It gets:

| Variable | What it is |
|---|---|
| `locale` | the current language, such as `en` or `pt-BR` |
| `app_name` | the application's name |
| `message` | your message, if there is one |
| `ends_at` | when maintenance ends, in UTC, if it does by itself |
| `retry_after` | seconds until a client should try again |

Or name any view of yours with `MAINTENANCE_VIEW`.

The page needs the `minijinja` feature of `laravel-rust`, which applications have by default.

## In other languages

The page's own texts are translated by your application's
[`lang` files](https://github.com/laravel/rust-framework/blob/0.x/docs/localization.md). The package brings English only. Copy
these into, say, `lang/es.json` and fill them in; an empty one stays English:

```json
{
    ":app — Maintenance": "",
    "Under Maintenance": "",
    "We are performing scheduled maintenance. We'll be back shortly!": "",
    "Maintenance in progress": "",
    "Back online in": "",
    "Hours": "",
    "Minutes": "",
    "Seconds": "",
    "Please try again later": "",
    "Retry in :time": ""
}
```

The page answers before the request reaches your routes, so it is in `APP_LOCALE`, unless a global
middleware that runs earlier chose another language. Your own message is shown as you wrote it.

## JSON

A client that asks for JSON gets the status `503` and:

```json
{ "message": "We'll be back in 30 minutes" }
```
