-- Phase 1: identities, memberships, sessions, subscriptions, audit log,
-- idempotency keys and platform flags.
--
-- Requires PostgreSQL 15+ (ON DELETE SET NULL with a column list).

-- Business profile columns (types/settings.ts BusinessProfile) and the
-- per-business entitlement state. Quota checks lock this row FOR UPDATE.
ALTER TABLE organizations
  ADD COLUMN email              text   NOT NULL DEFAULT '',
  ADD COLUMN phone              text   NOT NULL DEFAULT '',
  ADD COLUMN address            text   NOT NULL DEFAULT '',
  ADD COLUMN timezone           text   NOT NULL DEFAULT 'UTC',
  -- Super Admin quota overrides (Partial<PlanLimits>): a missing key means
  -- "use the plan's limit"; an explicit JSON null means unlimited.
  ADD COLUMN limit_overrides    jsonb  NOT NULL DEFAULT '{}'::jsonb
    CHECK (jsonb_typeof(limit_overrides) = 'object'),
  ADD COLUMN storage_used_bytes bigint NOT NULL DEFAULT 0 CHECK (storage_used_bytes >= 0),
  ADD COLUMN suspended_reason   text;

-- A person who can sign in. Not tenant data: one user may belong to several
-- businesses through organization_members.
CREATE TABLE users (
  id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  -- Stored normalized (trimmed, lower case), like normalizeEmail() in the web app.
  email         text NOT NULL CHECK (email = lower(btrim(email)) AND email <> ''),
  name          text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 120),
  password_hash text NOT NULL,
  created_at    timestamptz NOT NULL DEFAULT now(),
  updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email_key ON users (email);
CREATE TRIGGER users_set_updated_at BEFORE UPDATE ON users
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- One person's access to one business (types/team.ts Member). The member id
-- is what the web app calls Actor.id.
CREATE TABLE organization_members (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  user_id         uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  role            text NOT NULL CHECK (role IN ('owner', 'admin', 'marketer', 'agent', 'viewer')),
  status          text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'deactivated')),
  joined_at       timestamptz NOT NULL DEFAULT now(),
  last_login_at   timestamptz,
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, user_id)
);
CREATE INDEX organization_members_user_idx ON organization_members (user_id);
-- Exactly one Owner per business; ownership transfer swaps it in one transaction.
CREATE UNIQUE INDEX organization_members_one_owner ON organization_members (organization_id)
  WHERE role = 'owner';

-- Signed-in devices. The refresh token itself is never stored, only its
-- SHA-256. Rotation replaces token_hash and keeps the previous hash briefly to
-- tell a two-tab race from a stolen token being replayed.
CREATE TABLE user_sessions (
  id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id             uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  token_hash          bytea NOT NULL UNIQUE,
  previous_token_hash bytea,
  rotated_at          timestamptz,
  device              text NOT NULL,
  location            text NOT NULL DEFAULT '—',
  user_agent          text,
  ip                  text,
  created_at          timestamptz NOT NULL DEFAULT now(),
  last_active_at      timestamptz NOT NULL DEFAULT now(),
  expires_at          timestamptz NOT NULL,
  revoked_at          timestamptz,
  revoked_reason      text
);
CREATE INDEX user_sessions_user_idx ON user_sessions (user_id) WHERE revoked_at IS NULL;
CREATE INDEX user_sessions_previous_hash_idx ON user_sessions (previous_token_hash)
  WHERE previous_token_hash IS NOT NULL;

-- Login throttling: failed attempts per email and per client IP in a sliding
-- window. Rows older than the window are deleted as they are read.
CREATE TABLE login_attempts (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  email        text NOT NULL,
  ip           text NOT NULL,
  attempted_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX login_attempts_email_idx ON login_attempts (email, attempted_at);
CREATE INDEX login_attempts_ip_idx ON login_attempts (ip, attempted_at);

-- types/billing.ts Subscription. Entitlements change only after a verified
-- payment webhook (Phase 9); registration starts a trial.
CREATE TABLE subscriptions (
  organization_id      uuid PRIMARY KEY REFERENCES organizations (id) ON DELETE CASCADE,
  plan_id              text NOT NULL CHECK (plan_id IN ('starter', 'growth', 'pro', 'enterprise')),
  status               text NOT NULL CHECK (status IN ('trial', 'active', 'past_due', 'suspended', 'cancelled', 'expired')),
  cycle                text NOT NULL CHECK (cycle IN ('monthly', 'yearly')),
  current_period_end   timestamptz NOT NULL,
  cancel_at_period_end boolean NOT NULL DEFAULT false,
  trial_ends_at        timestamptz,
  updated_at           timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER subscriptions_set_updated_at BEFORE UPDATE ON subscriptions
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- types/team.ts AuditEntry. The actor's name is copied at write time so the
-- history survives renames and removals.
CREATE TABLE audit_log (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  actor_member_id uuid,
  actor_name      text NOT NULL,
  action          text NOT NULL,
  resource        text,
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  FOREIGN KEY (organization_id, actor_member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE SET NULL (actor_member_id)
);
CREATE INDEX audit_log_org_time_idx ON audit_log (organization_id, created_at DESC);
CREATE INDEX audit_log_org_resource_time_idx ON audit_log (organization_id, resource, created_at DESC);

-- Idempotency-Key handling for non-repeatable POSTs (campaign launch).
-- A key is bound to one request body (request_hash) and replays its stored
-- response. Rows expire after 24 hours.
CREATE TABLE idempotency_keys (
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  scope           text NOT NULL,
  key             text NOT NULL CHECK (length(key) BETWEEN 1 AND 200),
  request_hash    bytea NOT NULL,
  response_status smallint,
  response_body   jsonb,
  created_at      timestamptz NOT NULL DEFAULT now(),
  completed_at    timestamptz,
  expires_at      timestamptz NOT NULL DEFAULT now() + interval '24 hours',
  PRIMARY KEY (organization_id, scope, key)
);
CREATE INDEX idempotency_keys_expires_idx ON idempotency_keys (expires_at);

-- Zenvora-wide switches (Super Admin → Platform Settings; that panel stays on
-- the web mock for now). Registration checks new_signups.
CREATE TABLE platform_flags (
  key         text PRIMARY KEY,
  enabled     boolean NOT NULL,
  description text NOT NULL DEFAULT '',
  updated_at  timestamptz NOT NULL DEFAULT now()
);
INSERT INTO platform_flags (key, enabled, description)
VALUES ('new_signups', true, 'Allow new businesses to sign up.');
