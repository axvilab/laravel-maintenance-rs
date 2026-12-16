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
| `app_name` | the application's name |
| `message` | your message, if there is one |
| `ends_at` | when maintenance ends, in UTC, if it does by itself |
| `retry_after` | seconds until a client should try again |

Or name any view of yours with `MAINTENANCE_VIEW`.

The page needs the `minijinja` feature of `laravel-rust`, which applications have by default.

## JSON

A client that asks for JSON gets the status `503` and:

```json
{ "message": "We'll be back in 30 minutes" }
```
