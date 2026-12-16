---
title: Paths that stay open
summary: Keep health checks and webhooks working during maintenance.
order: 4
---

# Paths that stay open

A load balancer's health check must not fail during maintenance, and a payment webhook shouldn't be lost:

```ini
MAINTENANCE_EXCEPT=up,api/health,webhooks/*
```

A `*` stands for anything.
