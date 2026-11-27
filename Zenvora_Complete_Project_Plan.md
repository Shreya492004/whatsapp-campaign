# Zenvora --- Complete Project Plan

**Version:** 1.0 \| **Planning date:** 26 November 2026

## 1. Executive Summary

Zenvora is a subscription-based, multi-tenant SaaS platform for
businesses to manage customer communication through the official Meta
WhatsApp Business Platform. Each customer organization connects its own
WhatsApp Business Account (WABA). Zenvora provides contacts, templates,
campaigns, a shared inbox, automation, team management, analytics,
storage and subscription management.

The product has three areas: 1. **Public Website** --- product
information, features, pricing, FAQs, registration and login. 2.
**Business Admin Panel** --- the customer organization's workspace. 3.
**Super Admin Panel** --- Zenvora's internal platform management
console.

**Immediate development priority:** Business Admin Panel. Build the
functional modules first and the Dashboard last.

Core principles: - Strict multi-tenant data isolation. - One shared
Admin Panel for every plan. - Plan entitlements, role permissions and
usage quotas are separate checks. - Every employee has an individual
login; credentials are never shared. - Customers authorize their own
Meta assets; never ask for Meta passwords. - Follow Meta WhatsApp
policies, template rules, opt-in and opt-out requirements. - Clearly
separate Zenvora subscription fees from Meta messaging charges.

## 2. Users and Roles

  -----------------------------------------------------------------------
  User                                Responsibility
  ----------------------------------- -----------------------------------
  Visitor                             Views public website and pricing

  Business Owner                      Registers and owns the organization

  Organization Admin                  Manages day-to-day workspace and
                                      team operations within permissions

  Marketer                            Manages contacts, templates and
                                      campaigns

  Agent                               Handles assigned conversations

  Viewer                              Read-only access to permitted data

  Zenvora Super Admin                 Manages tenants, plans,
                                      subscriptions and platform settings

  Support Staff                       Provides controlled, audited
                                      customer support
  -----------------------------------------------------------------------

Suggested organization roles: **Owner, Admin, Marketer, Agent, Viewer**.
Owner retains critical ownership powers. Admin can manage daily
operations and invite members when permitted.

## 3. Technology Stack

  Layer              Recommended technology
  ------------------ ------------------------------------------------------
  Frontend           React + TypeScript
  UI                 Material UI (MUI)
  Routing            React Router
  API state          TanStack React Query
  Forms/validation   React Hook Form + Zod
  Backend            NestJS + TypeScript
  Database           PostgreSQL
  ORM                TypeORM
  Queue              Redis + BullMQ
  Authentication     JWT access tokens + refresh-token rotation
  File storage       S3-compatible object storage
  WhatsApp           Meta WhatsApp Cloud API
  Payments           Suitable payment gateway
  Deployment         Docker + Nginx + HTTPS
  Monitoring         Structured logs, error tracking and queue monitoring

Keep secrets on the backend. Never expose Meta tokens, payment secrets
or SMTP credentials in frontend code.

## 4. Overall Architecture

``` text
Public Website
      |
Business Admin (React + TypeScript)
      |
NestJS REST API
      |
      +-- Authentication / Authorization
      +-- Organizations / Tenant Services
      +-- Team Members / Roles
      +-- WhatsApp Accounts / Webhooks
      +-- Contacts / Segments
      +-- Templates / Campaigns
      +-- Inbox / Automation
      +-- Analytics / Billing / Storage
      |
      +-- PostgreSQL + TypeORM
      +-- Redis + BullMQ
      +-- S3-compatible Object Storage
      +-- Meta WhatsApp Cloud API
      +-- Payment Gateway

Super Admin Panel --> Protected Super Admin APIs
```

## 5. Public Website

Suggested pages: - Home - Features - Use Cases / Industries - Pricing -
About - Contact - FAQs - Privacy Policy - Terms and Conditions - Sign
Up - Login

Primary actions: Start Free Trial, Get Started, Contact Sales and Login.

## 6. Business Admin Panel --- Modules and Features

Recommended implementation order: 1. Team Members 2. WhatsApp Accounts
3. Contacts 4. Templates 5. Campaigns 6. Team Inbox 7. Automation 8.
Analytics & Reports 9. Subscription & Billing 10. Settings 11. Dashboard
(last)

### 6.1 Team Members

Purpose: invite employees and control their access.

Features: - List members and roles. - Invite by email. - Resend/revoke
pending invitations. - Assign/change roles according to permissions. -
Activate, deactivate or remove membership. - Show invitation status,
join date and last login. - Audit membership and role changes.

Invitation flow: 1. Owner/Admin enters email and selects a role. 2.
Backend checks permission and available seat quota. 3. Backend creates a
time-limited, single-use invitation. 4. Invitee receives an email. 5.
New Zenvora user creates an account; existing user logs in. 6. Invitee
accepts the invitation. 7. Backend adds the user to the inviter's
existing organization. 8. User enters that organization's workspace with
their own login.

**Important:** accepting an invitation must not create a new
organization. A user may belong to multiple organizations through
separate memberships.

### 6.2 WhatsApp Accounts

Purpose: connect the organization's official WhatsApp Business Account.

Features: - Meta Embedded Signup onboarding. - Connect WABA and phone
number. - Show connection and verification status. - Support multiple
accounts according to plan limits. - Select default sending account. -
Securely store tokens on backend. - Verify and process Meta webhooks. -
Display connection errors and reconnect options. - Authorized
disconnect.

Requirements include Meta Developer App setup, WhatsApp product
configuration, Embedded Signup, required permissions, webhook setup and
any required Meta review/business verification. Never request a
customer's Meta password.

### 6.3 Contacts

Purpose: maintain customer records for messaging and relationship
management.

Features: - Add/view/edit/delete contacts. - Search, filter, sort and
paginate. - CSV import/export. - Tags and custom fields. - Saved
audience segments. - Duplicate detection by normalized phone number. -
Contact activity/conversation history. - Consent status, source and
timestamp. - Opt-out status and suppression from campaigns.

Suggested fields: name, phone with country code, email, tags,
custom-field values, consent status/source/time, opt-out timestamp and
audit timestamps.

### 6.4 Templates

Purpose: create reusable WhatsApp message formats and submit them to
Meta.

Features: - Draft templates with category and language. - Header, body,
footer and supported buttons. - Friendly **Insert Variable** control. -
Preview using sample contact data. - Submit to Meta and synchronize
approval/rejection/paused status. - Filter templates by account,
language, category and status.

Example:

``` text
Hi {{1}},
Your booking for {{2}} is confirmed.
```

The business user should select friendly variables such as **Customer
Name** and **Destination**. Zenvora maps them to Meta placeholders:

  Placeholder   Friendly label   Data source
  ------------- ---------------- -----------------------
  `{{1}}`       Customer Name    `contact.name`
  `{{2}}`       Destination      `contact.destination`

The backend builds the ordered parameter array required by the approved
Meta template. Template name, language, placeholder order and components
must match. Only eligible approved templates should be used in
campaigns.

### 6.5 Campaigns

Purpose: send an approved template to a selected group of eligible
contacts.

Campaign flow: 1. Select WhatsApp account. 2. Select contacts, tags or
saved segment. 3. Exclude opted-out and ineligible contacts. 4. Select
approved template. 5. Map variables to contact/custom-field data. 6.
Preview messages and recipient count. 7. Optionally send a test message.
8. Send now or schedule if plan allows. 9. Confirm. 10. Backend queues
messages and tracks status using webhook events.

Features: - Draft, scheduled and campaign history. - Recipient
eligibility summary. - Variable mapping and preview. - Schedule/timezone
support. - Pause/cancel where supported. - Per-recipient statuses and
export. - Duplicate-send prevention.

Suggested statuses: Draft, Scheduled, Processing, Completed, Paused,
Failed, Cancelled.

Use Redis/BullMQ, batching, rate limits, retries, idempotency and
webhook status updates. An API acceptance is not proof of delivery.

### 6.6 Team Inbox

Purpose: let employees manage incoming WhatsApp conversations in one
workspace.

Features: - Conversation list and message history. - Send replies. -
Assign/reassign agents. - Open, Pending and Resolved states. - Internal
notes (never sent to customer). - Labels, search and filters. - Unread
indicators and timestamps. - Contact details panel and activity history.

Respect WhatsApp conversation windows, template requirements and Meta
messaging rules.

### 6.7 Automation

Purpose: automate permitted customer and internal workflows.

MVP: - Welcome response. - Keyword-based response. - Business-hours
response. - Assign conversation to an agent. - Basic follow-up. - Agent
notification.

Later: - Visual workflow builder. - Triggers, conditions, delays,
branches and actions. - Workflow history, analytics and reusable
templates.

Add loop prevention, rate limits, consent checks and Meta policy
enforcement.

### 6.8 Analytics & Reports

Metrics: - Sent/processed, delivered, read and failed messages. -
Campaign performance. - Contact growth and opt-outs. - Agent workload
and response metrics where data supports them.

Features: - Date, campaign and WhatsApp account filters. - CSV export. -
Plan-based reporting history and advanced metrics.

A read receipt does not prove a purchase or conversion. Label metrics
accurately.

### 6.9 Subscription & Billing

Features: - Current plan, subscription status and renewal date. -
Upgrade/downgrade. - Billing cycle. - Payment history and invoices. -
Failed payment alerts. - Cancel/renewal settings. - Usage and quota
summary. - Add-ons if introduced. - Clear distinction between Zenvora
fees and Meta charges.

Possible statuses: Trial, Active, Past Due, Suspended, Cancelled,
Expired. Update subscription entitlements only after the backend
verifies the payment provider webhook.

### 6.10 Settings

**Business Profile:** organization name, logo, email, phone, address,
timezone.\
**Personal Profile:** name, email, profile image and password/security
options.\
**Preferences:** timezone, date/time format, language if supported.\
**Security:** active sessions, logout sessions, password change, MFA
when implemented.\
**Notifications:** campaign, failed-message, invitation, billing and
system alerts.\
**Activity Logs:** user, action, resource, timestamp and metadata.

### 6.11 Dashboard --- Build Last

After the modules are working, aggregate: - Connected WhatsApp
accounts. - Total contacts. - Campaigns this month. -
Sent/delivered/read/failed messages. - Recent campaigns and
conversations. - Team activity. - Automation status. - Current plan and
usage. - Storage used/available. - Important alerts.

All widgets must use real backend data and respect role permissions.

## 7. Subscription Plans and Limits

### 7.1 Competitor-informed direction

Competitor pricing pages reviewed during planning show different
approaches: some offer unlimited stored contacts and differentiate by
tags, custom fields, segments, seats, automation, APIs and reports;
others publish broadcast-recipient or seat limits.

Reference pages (verify current details before launch): - [AiSensy
Pricing](https://aisensy.com/pricing) - [Interakt
Pricing](https://www.interakt.shop/pricing/) - [Gallabox
Pricing](https://gallabox.com/pricing/) - [WATI
Pricing](https://www.wati.io/pricing/)

These are market references, not a promise that every competitor uses
the same quota model.

### 7.2 Proposed Zenvora plans

**Draft proposal only --- validate costs and demand before publishing.**

  --------------------------------------------------------------------------
  Feature /            Starter          Growth             Pro Enterprise
  Limit                                                        
  ------------ --------------- --------------- --------------- -------------
  Stored           Unlimited\*     Unlimited\*     Unlimited\* Custom/fair
  contacts                                                     use

  WhatsApp                   1               2               5 Custom
  accounts                                                     

  Team members               2               5              15 Custom

  Custom                     5              20              50 Custom
  fields                                                       

  Tags                      10              50             100 Custom

  Saved                      2              10              25 Custom
  segments                                                     

  File storage            1 GB            5 GB           20 GB Custom

  Automation                 1               5              25 Custom
  workflows                                                    

  Basic                    Yes             Yes             Yes Yes
  templates                                                    

  Campaign               Basic          Higher          Higher Custom
  allowance                                                    

  Campaign          No/limited             Yes             Yes Yes
  scheduling                                                   

  Team Inbox             Basic        Standard        Advanced Custom

  Analytics              Basic        Campaign        Advanced Custom
                                       reports                 

  CSV export           Limited             Yes             Yes Yes

  API access        No/limited        Optional             Yes Custom

  Support             Standard Priority option        Priority Agreed SLA
  --------------------------------------------------------------------------

\*Unlimited stored contacts should still have fair-use and anti-abuse
safeguards. It does not mean unlimited messages or unlimited Meta usage.

### 7.3 Define quota terms clearly

-   **Stored contacts:** customer records saved in Contacts.
-   **Campaign recipients:** unique contacts included in campaigns
    during a billing period, if this quota is used.
-   **Message usage:** WhatsApp messages sent/processed, subject to Meta
    pricing and platform limits.
-   **Team members:** active organization memberships.
-   **Storage:** uploaded files and retained media.

If recipient quotas are introduced, decide whether they count unique
monthly recipients or every recipient-send event. UI, terms and backend
must use one definition.

### 7.4 Storage policy

Storage is file/media space, not contact count. It can include: - Logos
and profile images. - Campaign images/videos. - PDF brochures and
documents. - Retained chat attachments. - CSV imports/exports. -
Generated reports.

Proposed limits: Starter 1 GB, Growth 5 GB, Pro 20 GB, Enterprise
custom. Show used/available space. Define file types, maximum sizes,
retention and deletion rules. Paid add-ons can be considered later.

### 7.5 One Admin Panel for every plan

Use one React application and one backend. Do not build separate panels
for Starter, Growth and Pro.

Every protected action must check: 1. **Plan entitlement:** is the
feature included? 2. **Role permission:** may this user perform it? 3.
**Usage limit:** is quota available? 4. **Resource state:** is the
subscription/account/resource valid?

Allow only when all checks pass. Frontend may show/hide or lock
features, but backend enforcement is mandatory. On upgrade, verified
payment updates entitlements. On downgrade, preserve data and clearly
restrict new over-limit actions rather than silently deleting records.

### 7.6 Dynamic plan configuration

Suggested tables: - `plans` - `plan_features` - `plan_limits` -
`subscriptions` - `subscription_history` - `payments` - `invoices` -
`usage_records` - `organization_addons` (optional)

Super Admin should manage plan definitions and limits without hardcoding
them throughout the application.

## 8. Super Admin Panel

Modules: 1. **Platform Overview:** organizations, subscription states,
registrations, verified payment summary, queue/webhook health. 2.
**Organizations:** search/view tenants, status, plan, usage, users and
connected account status; suspend/reactivate with reason and audit. 3.
**Users/Support:** controlled support access with least privilege and
audit. 4. **Plans:** create/edit/archive plans, features, limits, trials
and display order. 5. **Subscriptions:** status, payment events,
invoices and failed payments. 6. **Usage:** seats, storage, campaigns
and quota adjustments with reason. 7. **Integration Health:** WhatsApp
connection, webhook and queue errors. 8. **Audit Logs:** sensitive admin
actions. 9. **Platform Settings:** approved global configuration and
feature flags.

Super Admin access must be separate from tenant roles. Never use an
unrestricted hidden backdoor for support.

## 9. Logical Database Design

### Identity and tenancy

-   `users`
-   `organizations`
-   `organization_users`
-   `invitations`
-   `roles`
-   `permissions`
-   `role_permissions`
-   `user_sessions`
-   `audit_logs`

### WhatsApp

-   `whatsapp_accounts`
-   `whatsapp_phone_numbers`
-   `whatsapp_credentials` (encrypted secrets or secure references)
-   `webhook_events`

### Contacts

-   `contacts`
-   `tags`
-   `contact_tags`
-   `custom_fields`
-   `contact_custom_field_values`
-   `segments`
-   `segment_rules`
-   `contact_consents`
-   `contact_import_jobs`

### Templates and campaigns

-   `message_templates`
-   `template_components`
-   `template_variables`
-   `campaigns`
-   `campaign_recipients`
-   `campaign_events`
-   `message_logs`

### Inbox and automation

-   `conversations`
-   `conversation_assignments`
-   `messages`
-   `conversation_notes`
-   `conversation_labels`
-   `automation_workflows`
-   `automation_versions`
-   `automation_runs`
-   `automation_steps`

### Billing and files

-   `plans`
-   `plan_features`
-   `plan_limits`
-   `subscriptions`
-   `subscription_history`
-   `payments`
-   `invoices`
-   `usage_records`
-   `storage_objects`
-   `organization_addons` (optional)

### Tenant isolation rules

Every organization-owned record must carry `organization_id` or relate
to an organization-owned parent. Every query/mutation must scope to the
authenticated organization. Never trust a browser-supplied organization
ID without verifying membership. Add tenant-scoped indexes/constraints
and tests proving that one tenant cannot access another tenant's
records.

## 10. Backend API Structure

Suggested prefix: `/api/v1`

``` text
/auth
/organizations
/organization-members
/invitations
/roles
/permissions
/whatsapp-accounts
/whatsapp/webhooks
/contacts
/tags
/custom-fields
/segments
/templates
/campaigns
/conversations
/messages
/automation
/analytics
/subscription
/plans
/payments
/invoices
/usage
/storage
/settings
/audit-logs
/super-admin
```

Use DTO validation, authorization guards, pagination, consistent errors,
filtering and tenant scoping.

Example endpoints: - `POST /auth/register` - `POST /auth/login` -
`POST /invitations` - `POST /invitations/accept` - `GET /contacts` -
`POST /contacts/import` - `POST /whatsapp-accounts/connect` -
`POST /templates` - `POST /campaigns` - `POST /campaigns/:id/schedule` -
`GET /analytics/campaigns` - `GET /subscription/current`

## 11. Main End-to-End Workflows

### Business registration

1.  Visitor signs up with business and owner details.
2.  Backend validates and creates user and organization.
3.  Owner membership is created.
4.  Trial or selected subscription state is assigned.
5.  Email verification is completed if required.
6.  Owner enters the Admin Panel.

### WhatsApp connection

1.  Authorized user starts Meta Embedded Signup.
2.  User authorizes their business assets through Meta.
3.  Backend validates onboarding result.
4.  Required identifiers and credentials are stored securely.
5.  Webhooks are verified and processed.
6.  Connection status is shown.

### Campaign send

1.  Select account, audience and approved template.
2.  Backend checks plan, role, quota and account state.
3.  Exclude opted-out/ineligible contacts.
4.  Preview recipients and variable values.
5.  User confirms.
6.  Create campaign and recipient records.
7.  Queue processes messages with limits and retries.
8.  Webhooks update statuses.
9.  Reports aggregate recorded events.

### Subscription upgrade

1.  User selects plan.
2.  Backend creates checkout/payment session.
3.  Provider processes payment.
4.  Backend verifies webhook signature/event.
5.  Subscription and entitlements update.
6.  UI refreshes access and usage.
7.  Payment history is recorded.

## 12. Security, Privacy and Compliance

-   Hash passwords with a modern password-hashing algorithm.
-   Use short-lived access tokens and secure refresh-token
    rotation/revocation.
-   Add email verification and authentication rate limits.
-   Consider MFA for Owners and Super Admins.
-   Enforce permissions and plan entitlements in backend
    guards/services.
-   Verify organization membership on every tenant request.
-   Encrypt sensitive tokens at rest.
-   Use HTTPS; never log secrets.
-   Validate inputs and secure file uploads.
-   Use private object storage and signed URLs.
-   Define retention, export and deletion rules.
-   Back up PostgreSQL and test restore.
-   Record audit events for role changes, invitations, WhatsApp
    connection, template submission, campaign send, billing and Super
    Admin actions.
-   Obtain and retain appropriate WhatsApp opt-in records.
-   Respect opt-outs and suppress opted-out contacts.
-   Follow approved-template and conversation-window rules.
-   Monitor quality, failures and account restrictions.

## 13. File Storage Design

Store large files in object storage, not as large binary values in
PostgreSQL. Keep metadata such as organization ID, object key, original
name, MIME type, size, uploader, timestamp, related resource and
retention state.

Controls: - Per-plan storage quota. - File type and size restrictions. -
Tenant-scoped authorization. - Signed URLs. - Malware scanning where
feasible. - Cleanup for temporary uploads. - Attachment/export retention
policy. - User-visible storage usage.

Contact count and file storage are separate measures.

## 14. Background Jobs and Reliability

Use Redis + BullMQ for: - Campaign sends. - Webhook processing. - CSV
imports/exports. - Analytics aggregation. - Email/notifications. -
Automation execution. - Storage cleanup.

Implement: - Idempotency for sends and webhook events. - Retry with
backoff. - Failed/dead-letter job handling. - Per-account rate limits
and concurrency control. - Queue monitoring and alerts. - Provider
message ID correlation. - Safe retry behavior to prevent duplicate
messages.

## 15. UX and Navigation

Business Admin sidebar: 1. Dashboard 2. Team Members 3. WhatsApp
Accounts 4. Contacts 5. Templates 6. Campaigns 7. Team Inbox 8.
Automation 9. Analytics & Reports 10. Subscription & Billing 11.
Settings

Build modules before Dashboard even though Dashboard appears first.

UX standards: - Consistent layout, page headers and breadcrumbs. -
Search, filters, sorting and pagination. - Loading, empty, success and
error states. - Confirm destructive actions. - Clear validation
messages. - Accessible labels and keyboard support. - Responsive
layout. - Clear locked-feature/quota messages. - Show timezone for
scheduled campaigns. - Friendly variable labels rather than technical
placeholders.

## 16. Implementation Roadmap

### Phase 0 --- Foundation

-   Confirm requirements and plan definitions.
-   Create repositories and project structure.
-   Configure React/TypeScript/MUI and NestJS.
-   Configure PostgreSQL, TypeORM migrations and environments.
-   Add validation, error handling, logging and CI.

### Phase 1 --- Authentication and Multi-tenancy

-   Registration/login.
-   Organization creation and owner membership.
-   JWT/refresh sessions.
-   Organization context.
-   Roles/permissions.
-   Tenant isolation tests.
-   Invitations and acceptance.

### Phase 2 --- Admin Shell and Team Members

-   Sidebar, layout and protected routes.
-   Team list and invitations.
-   Role assignment and membership status.
-   Backend permission enforcement.

### Phase 3 --- WhatsApp Integration

-   Meta app and WhatsApp product setup.
-   Embedded Signup.
-   Secure account/token handling.
-   Webhook verification and processing.
-   Connection status and error handling.

### Phase 4 --- Contacts

-   CRUD, CSV import/export.
-   Tags, custom fields and segments.
-   Consent/opt-out and duplicate handling.

### Phase 5 --- Templates

-   Template builder.
-   Friendly variable insertion and mapping.
-   Preview and Meta submission.
-   Approval-status synchronization.

### Phase 6 --- Campaigns

-   Audience/template selection.
-   Variable preview and test send.
-   Send-now and scheduling.
-   Queue, limits, retries, idempotency and webhook tracking.

### Phase 7 --- Team Inbox

-   Incoming messages and conversation history.
-   Reply, assignment, status, notes and labels.
-   Agent access rules.

### Phase 8 --- Automation

-   Basic triggers/actions.
-   Welcome, keyword, business-hours and assignment workflows.
-   History and safety controls.

### Phase 9 --- Analytics, Billing and Storage

-   Reports and exports.
-   Entitlement engine and usage counters.
-   Checkout and verified payment webhooks.
-   Invoice history and storage quotas.

### Phase 10 --- Settings and Dashboard

-   Profile, preferences, notifications, security and audit views.
-   Dashboard based on real module data.

### Phase 11 --- Super Admin and Production

-   Tenant and plan management.
-   Subscription/usage controls.
-   Platform monitoring.
-   Security, load and failure testing.
-   Backup/restore validation.
-   Production deployment and support runbooks.

## 17. Testing and Acceptance Checklist

**Tenant isolation** - Tenant A cannot access Tenant B's contacts,
campaigns, messages, files or billing. - Changing organization ID in a
request cannot bypass membership checks. - Multi-organization users can
access only memberships they hold.

**Roles and invitations** - Owner-only actions are protected. -
Admin/Marketer/Agent/Viewer access matches permissions. - Backend
rejects unauthorized requests even if frontend controls are bypassed. -
New and existing users can accept invitations into the existing
organization. - Expired, revoked and reused invitation tokens are
rejected. - Seat limits are enforced safely.

**WhatsApp and campaigns** - Invalid webhook signatures are rejected. -
Duplicate webhooks do not duplicate processing. - Revoked credentials
prevent sending. - Opted-out contacts are excluded. - Variables map
correctly. - Duplicate sends are prevented. - Scheduling respects
timezone. - Failed jobs can be inspected and safely retried. - Metrics
reflect provider/webhook events.

**Billing and storage** - Failed/unverified payment cannot unlock paid
features. - Upgrade applies correct entitlements. - Downgrade preserves
data and handles over-limit state. - Usage remains consistent under
concurrent requests. - Cross-tenant file access is blocked. - File type,
size and quota limits work.

## 18. Decisions to Finalize Before Launch

1.  Final plan prices and billing cycles.
2.  Trial duration and trial limits.
3.  Campaign-recipient quota definition.
4.  Paid add-ons for seats, storage or WhatsApp accounts.
5.  Chat attachment and export retention periods.
6.  Supported countries, currencies, taxes and payment gateway.
7.  Support hours and Enterprise SLA.
8.  Meta onboarding, app review and business verification requirements.
9.  Data export, retention and account deletion policy.
10. Whether Zenvora will remain a Tech Provider or pursue another Meta
    partner/commercial arrangement.

**Billing distinction:** Zenvora subscription pays for the platform and
plan features. Meta/WhatsApp messaging charges are separate unless
Zenvora later qualifies for and implements a suitable Meta-managed
billing or Solution Provider arrangement. Ordinary Tech Provider status
must not be assumed to allow automatic rebilling of Meta usage.

## 19. Recommended MVP

Build the first usable release in this order: 1. Authentication and
organization creation. 2. Owner/Admin roles and team invitations. 3.
Official WhatsApp account connection. 4. Contacts, CSV import, tags and
consent tracking. 5. Template creation and approval-status sync. 6.
Basic campaign sending with queue and webhook tracking. 7. Basic Team
Inbox. 8. Basic subscription and plan enforcement. 9. Basic
usage/campaign reporting. 10. Minimal Super Admin organization and plan
management.

Advanced visual automation, extensive analytics, complex add-ons and
enterprise integrations can follow after core messaging and inbox
workflows are stable.

## 20. Final Product Rules

1.  Zenvora is multi-tenant; tenant isolation is mandatory.
2.  One shared Business Admin Panel serves all plans.
3.  Access = **Plan Entitlement + Role Permission + Usage Limit +
    Resource State**.
4.  Roles are distinct and backend-enforced.
5.  Every employee uses an individual account.
6.  Invitation acceptance joins the existing organization.
7.  Contacts, campaign recipients, messages and file storage are
    different concepts.
8.  Unlimited stored contacts is the initial proposal, with fair-use
    safeguards.
9.  Proposed storage: 1 GB / 5 GB / 20 GB / Enterprise custom.
10. Meta policy, opt-in, opt-out and approved-template rules must be
    respected.
11. Campaign sending uses queues, rate limits, retries and idempotency.
12. Payment and webhook events are verified before state changes.
13. Dashboard is implemented after its source modules.
14. Super Admin and support actions are restricted and audited.
15. Plan prices and quotas are drafts until validated.

------------------------------------------------------------------------

**End of Zenvora Complete Project Plan**
