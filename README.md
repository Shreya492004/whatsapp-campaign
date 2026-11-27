# Zenvora workspace

The project is a small npm-workspaces monorepo:

- `apps/web`: React, TypeScript, Vite and React Router. Contains the public website, the Business Admin panel and the Super Admin panel described in `Zenvora_Complete_Project_Plan.md`.
- `apps/api`: NestJS API with a health endpoint at `/api/health`.

## Requirements

Node.js 22 or later and npm.

## Install and run

```sh
npm install
npm run dev:api
```

In another terminal:

```sh
npm run dev:web
```

The frontend is served at `http://localhost:5173` and proxies `/api` requests to
the NestJS server at `http://localhost:3000`.

Build both applications with `npm run build`.

## Frontend status: general-purpose demo, no backend yet

Zenvora is built for any business that talks to customers on WhatsApp. There is no
industry selection: every business signs up, gets its own empty workspace on a trial,
and sets up its own tags, custom fields and templates (with a general template library
to start from).

The web app runs on a multi-tenant mock store (`apps/web/src/services/store.ts`):
`platform` holds Zenvora-wide data (plans, payments, Super Admin records) and `tenants`
holds one isolated data set per business. It is saved in the browser's localStorage, so
businesses created with Sign up survive a reload. Each `services/*Service.ts` file mirrors
one `/api/v1` area and already runs the checks the backend must enforce (role permission,
plan entitlement, usage quota, resource state). Replace each method with a real API call
when the NestJS endpoints exist; the pages don't need to change.

There is **no real authentication**. Ways in:

- **Sign up** (`/signup`) creates a new business. Log in again later with the same email and any password.
- **Demo accounts** on `/login` belong to the sample business "Demo Company" (any password).
  Inside it, the sidebar's "Demo · preview as role" switches between the five roles.
- `staff@zenvora.app` opens the Super Admin panel.
- A person invited to several businesses gets a business picker at login and a switcher in the sidebar.

"Reset demo data" (on the login page's Demo accounts box, or Super Admin → Platform Settings)
deletes every business created in the browser and restores the sample data.

Simulated parts, each labelled in the UI:

- Meta Embedded Signup (WhatsApp Accounts) and template review (Templates → Sync status).
- Campaign sending and delivery webhooks (statuses progress over about 12 seconds).
- The payment provider checkout (Billing → simulate success or failure).

Open decisions from §18 of the plan are placeholders in code: plan prices and currency
(`config/plans.ts`, marked draft), and the legal page text.

## Frontend structure (`apps/web/src`)

- `features/<module>/`: one folder per module (page plus `components/`).
- `components/common/`: shared UI (Button, Modal, DataTable, Fields, Tabs, Toast…).
- `services/`: mock API layer and shared business rules (`audience.ts`, `campaignEngine.ts`).
- `config/`: permissions matrix, navigation per role, plans, automation types.
- `layouts/`: public site, Business Admin and Super Admin shells.
