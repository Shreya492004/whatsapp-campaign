# Zenvora workspace

The repository has two applications:

- `apps/web`: React, TypeScript, Vite and React Router. Contains the public website, the Business Admin panel and the Super Admin panel described in `Zenvora_Complete_Project_Plan.md`. It is the only npm workspace.
- `apps/api`: Rust API (axum, tokio, sqlx on PostgreSQL). A Cargo crate, not an npm package.
  Health check at `GET /api/health`; the versioned API lives under `/api/v1`.
- `compose.dev.yaml`: local PostgreSQL (port 5434) and, with `npm run dev:deps`, Mailpit (1025/8025). The MinIO entry needs a licensed image: MinIO no longer publishes anonymous ones.
- `deploy/`: production Dockerfiles, Nginx config, Compose stack and backups (see `deploy/README.md`).
- `.github/workflows/ci.yml`: fmt, clippy, API tests on PostgreSQL, Vitest, web build, image builds.

## Requirements

- Node.js 22 or later and npm.
- Rust stable (`rustup`). On Windows this repo builds with the `x86_64-pc-windows-gnu`
  toolchain and no Visual Studio. `windows-sys` needs a full `dlltool`. `.cargo/config.toml`
  points rustc at MSYS2's (`C:/msys64/ucrt64/bin/dlltool.exe`). If MSYS2 is installed
  somewhere else, edit that path. That `dlltool` line applies only to Windows GNU builds.
  The same file also sets, for every platform, a default `DATABASE_URL` for `cargo test`
  and `SQLX_OFFLINE=true`, so builds read the committed `apps/api/.sqlx` query data and
  never need a running database.
- Docker, for the development database.

## Install and run

```sh
npm install
npm run db:up      # PostgreSQL on 127.0.0.1:5434 (container zenvora-dev-postgres)
npm run db:seed    # optional: the sample business "Demo Company" (re-runnable)
npm run dev:api    # cargo run: applies migrations, listens on 127.0.0.1:8080
```

`db:seed` creates the five Demo Company accounts (`taylor@`, `priya@`, `arjun@`, `sofia@`
and `daniel@zenvora-demo.com`; Daniel is deactivated) with the password `DEMO_PASSWORD`
from `apps/api/.env.example` (development only).

In another terminal:

```sh
npm run dev:web
```

The frontend is served at `http://localhost:5173` and proxies `/api` requests to
the Rust API at `http://127.0.0.1:8080`.

`npm run dev:deps` also starts MinIO and Mailpit. `npm run db:down` stops everything and keeps the data volumes.

Ports 3000 and 5432 belong to another project on this machine. Nothing here uses them.

### API configuration

Every setting has a default that works with `compose.dev.yaml`. To override one, copy
`apps/api/.env.example` to `apps/api/.env`, or set it in the environment
(database, CORS, logging, secrets, and each integration's `*_MODE`: `MAIL_MODE`, `META_MODE`,
`PAYMENTS_MODE`, `STORAGE_MODE`; the file lists them all). Integrations default to fakes in
development; uploads go to `apps/api/.data/uploads`.
With `APP_ENV=production` the API refuses to start without a `JWT_SECRET` of 32+ bytes.

### Checks

```sh
npm run lint:api   # cargo fmt --check + cargo clippy -D warnings
npm run test:api   # cargo test (needs `npm run db:up`; each #[sqlx::test] gets its own database)
npm run build      # web build
```

Migrations live in `apps/api/migrations` and run automatically when the API starts
(`npm run db:migrate` applies them without starting it). After adding or changing a
`sqlx::query!` or a migration, run `npm run sqlx:prepare` (needs `db:up`) and commit
`apps/api/.sqlx`. It uses no sqlx-cli: it migrates the dev database, then compiles
with `SQLX_OFFLINE_DIR` so each macro writes its own query file.

Rules shared with the web app live in `shared/`: `permissions.json` (role permission
matrix) and `plans.json` (plan limits and features). The web app imports them, and the
API compiles them in and enforces them.

### Auth and tenancy (API)

- `POST /api/v1/auth/register | login | refresh | logout`, `GET /auth/me`,
  `POST /auth/choose-org`, `POST /auth/change-password`.
- Access token: 15-minute JWT in `Authorization: Bearer`. Refresh token: httpOnly
  `zenvora_refresh` cookie (path `/api/v1/auth`), rotated on every refresh.
- Business routes need `X-Org-Id`. The server checks the session, the membership and the
  route's permission (declared in the route table in `apps/api/src/routes/mod.rs`)
  before reading the request body.

Errors from the API always look like `{ "error": { "code": "...", "message": "..." } }`.
The `message` is written for the person using the app; the UI shows it as-is.

### API modules served by the backend

Every business service in `apps/web/src/services` calls the API. Only Super Admin still runs
on local sample data (`services/superAdminStore.ts`); it is out of scope for the API so far.

| Web service | API | Notes |
| --- | --- | --- |
| auth, team | `/auth`, `/team`, `/invitations` | invites by email (Mailpit in dev) |
| whatsapp | `/whatsapp-accounts`, `/webhooks/meta` | signed webhooks, stored once, processed by jobs |
| contacts | `/contacts`, `/tags`, `/custom-fields`, `/segments` | CSV import/export as jobs |
| templates | `/templates` | review status via Meta (fake in dev) |
| campaigns | `/campaigns` | `Idempotency-Key` on launch, one send per recipient |
| inbox, replies | `/conversations`, `/inbox`, `/saved-replies` | phone masking for agents on the server |
| automation | `/automation` | workflows, keyword actions, default action |
| chatbots | `/chatbots` | live bots run in the inbound pipeline |
| routing | `/routing` | teams, rules, cap per agent |
| sequences | `/sequences` | scheduler tick every minute (`sequences.tick` job) |
| billing | `/billing`, `/webhooks/payments` | plan changes only after a verified payment webhook |
| analytics | `/analytics` | 7, 30 or 90 days |
| settings | `/settings/*`, `/uploads`, `/files` | logo and photos count toward plan storage |
| notifications, dashboard | `/notifications`, `/dashboard`, `/workspace` | role-filtered |

**Inbound messages** (`apps/api/src/automation/pipeline.rs`): every customer message runs,
in one transaction serialized per customer: contact and conversation, ratings, campaign
replies, a waiting chatbot, keyword actions (with opt-out), chatbot keywords, workflows,
routing, then the default action. Replies are queued as `automation.send` jobs keyed by the
inbound message, so a replayed webhook sends nothing twice; automatic replies go out at
most once per contact per rule per 24 hours.

## Development data and simulated parts

Zenvora is built for any business that talks to customers on WhatsApp. Every business signs
up, gets its own workspace on a trial and sets up its own tags, fields and templates.

- **Sign up** (`/signup`) creates a real business through the API.
- **Demo accounts** on `/login` belong to "Demo Company" (`npm run db:seed`). Inside it, the
  sidebar's "Demo · preview as role" signs in as that role's demo account (development only).
- `staff@zenvora.app` opens the Super Admin panel (local sample data).

With the default fake integrations:

- WhatsApp sends are recorded by the fake Meta client; delivery statuses only change when a
  status webhook arrives (none are sent in development).
- Billing checkouts finish with the dev "simulate success/failure" buttons, which send a signed
  webhook through the same verification as the real provider. This endpoint returns 404 in
  production and with live payments.
- Emails are kept in memory (`MAIL_MODE=fake`) or caught by Mailpit (`MAIL_MODE=live`).

Open decisions from §18 of the plan are placeholders in code: plan prices and currency
(`shared/plans.json`, marked draft), the payment provider, and the legal page text.

## Frontend structure (`apps/web/src`)

- `features/<module>/`: one folder per module (page plus `components/`).
- `components/common/`: shared UI (Button, Modal, DataTable, Fields, Tabs, Toast…).
- `services/`: one `*Service.ts` per API area (`apiClient.ts` handles tokens, refresh and errors), plus the
  shared rules also ported to `apps/api/src/rules` (`segmentRules.ts`, `templateRules.ts`, `automationRules.ts`,
  `chatbotEngine.ts`, `sequenceRules.ts`, `inboxRules.ts`, `audience.ts`), checked against `shared/fixtures`
  by both Vitest and `cargo test`.
- `config/`: permissions matrix, navigation per role, plans, automation types.
- `layouts/`: public site, Business Admin and Super Admin shells.
