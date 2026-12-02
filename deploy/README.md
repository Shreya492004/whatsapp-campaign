# Deploying Zenvora

One host, Docker Compose: PostgreSQL 16, the API (Rust), the web app behind
Nginx (which also proxies `/api`), and nightly database backups.

## First deploy

1. Copy `deploy/.env.example` to `deploy/.env` and fill it in. Generate secrets with
   `openssl rand -base64 48` (JWT_SECRET) and `openssl rand -base64 32` (TOKEN_ENCRYPTION_KEY).
2. Put TLS in front of `WEB_PORT` (a load balancer, or a host Nginx with certificates)
   and point `APP_BASE_URL` at that HTTPS origin. Cookies are `Secure` in production.
3. `docker compose -f deploy/compose.prod.yaml --env-file deploy/.env up -d --build`
4. Check `https://<your-host>/api/health` returns `{"status":"ok"}`.

Migrations run when the API starts (`zenvora-migrate` is in the image for release jobs).
Production refuses to start without JWT_SECRET, TOKEN_ENCRYPTION_KEY and
PAYMENT_WEBHOOK_SECRET.

## Integrations

| Service | Setting | Webhook to register |
| --- | --- | --- |
| Meta WhatsApp Cloud API | `META_MODE=live`, `META_APP_ID`, `META_APP_SECRET`, `META_VERIFY_TOKEN` | `https://<host>/api/v1/webhooks/meta` (fields: messages, message_template_status_update, phone_number_quality_update) |
| Payments (Razorpay Payment Links) | `PAYMENTS_MODE=live`, `RAZORPAY_KEY_ID`, `RAZORPAY_KEY_SECRET`, `PAYMENT_WEBHOOK_SECRET` | `https://<host>/api/v1/webhooks/payments` (events: payment_link.paid, payment_link.expired, payment_link.cancelled) |
| Email (SMTP) | `SMTP_*`, `MAIL_FROM` | — |
| File storage (S3-compatible) | `S3_*` | — |

The payment provider is still an open decision (plan §18). Razorpay is implemented
because prices are in INR; another provider only needs the `PaymentProvider` trait
(`apps/api/src/integrations/payments.rs`).

## Backups

The `backup` service writes `pg_dump` files to the `backups` volume every 24 hours and
keeps `BACKUP_KEEP_DAYS` days. Copy that volume off the host as well. Restore:

```sh
docker compose -f deploy/compose.prod.yaml exec postgres \
  pg_restore --clean --if-exists --no-owner -U zenvora -d zenvora /path/to/zenvora-YYYYmmdd-HHMMSS.dump
```

Uploaded files live in the S3 bucket; enable versioning or replication there.

## Updating

`git pull`, then `docker compose -f deploy/compose.prod.yaml --env-file deploy/.env up -d --build`.
The API applies new migrations on start; deploy one API container at a time.
