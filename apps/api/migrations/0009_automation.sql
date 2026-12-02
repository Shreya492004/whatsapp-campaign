-- Phase 8: automation workflows, keyword actions, the default action,
-- chatbots (+ live sessions), teams and routing, sequences, and the
-- loop-prevention log for automatic replies.

ALTER TABLE organizations
  -- types/automation.ts DefaultAction.
  ADD COLUMN default_action jsonb NOT NULL
    DEFAULT '{"enabled": false, "message": "", "waitMinutes": 15, "oncePerDay": true}'::jsonb,
  -- types/routing.ts RoutingSettings.
  ADD COLUMN max_open_per_agent integer CHECK (max_open_per_agent IS NULL OR max_open_per_agent BETWEEN 1 AND 500),
  ADD COLUMN fallback_team_id uuid,
  ADD COLUMN routing_last_assigned jsonb NOT NULL DEFAULT '{}'::jsonb;

CREATE TABLE workflows (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL,
  type            text NOT NULL CHECK (type IN ('welcome', 'keyword', 'business_hours', 'assign', 'follow_up', 'agent_notify')),
  enabled         boolean NOT NULL DEFAULT true,
  config          jsonb NOT NULL DEFAULT '{}'::jsonb,
  -- Rules are checked top to bottom; the first match wins.
  position        integer NOT NULL DEFAULT 0,
  runs            integer NOT NULL DEFAULT 0,
  last_run_at     timestamptz,
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id)
);

CREATE TABLE workflow_runs (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  workflow_id     uuid,
  workflow_name   text NOT NULL,
  at              timestamptz NOT NULL DEFAULT now(),
  contact_name    text NOT NULL,
  result          text NOT NULL CHECK (result IN ('success', 'skipped', 'failed')),
  detail          text NOT NULL DEFAULT '',
  FOREIGN KEY (organization_id, workflow_id) REFERENCES workflows (organization_id, id) ON DELETE SET NULL (workflow_id)
);
CREATE INDEX workflow_runs_org_at_idx ON workflow_runs (organization_id, at DESC);

CREATE TABLE chatbots (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL,
  description     text NOT NULL DEFAULT '',
  enabled         boolean NOT NULL DEFAULT false,
  trigger         jsonb NOT NULL DEFAULT '{"kind": "keyword", "keywords": []}'::jsonb,
  blocks          jsonb NOT NULL DEFAULT '[]'::jsonb,
  connections     jsonb NOT NULL DEFAULT '[]'::jsonb,
  runs            integer NOT NULL DEFAULT 0,
  completed       integer NOT NULL DEFAULT 0,
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  updated_by      text NOT NULL DEFAULT '',
  UNIQUE (organization_id, id)
);

-- A chatbot running in one conversation: where it waits for the customer.
CREATE TABLE chatbot_sessions (
  organization_id uuid NOT NULL,
  conversation_id uuid NOT NULL,
  chatbot_id      uuid NOT NULL,
  waiting_at      text,
  resume_at       timestamptz,
  started_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (organization_id, conversation_id),
  FOREIGN KEY (organization_id, conversation_id) REFERENCES conversations (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, chatbot_id) REFERENCES chatbots (organization_id, id) ON DELETE CASCADE
);

CREATE TABLE keyword_actions (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  keywords        text[] NOT NULL,
  match           text NOT NULL CHECK (match IN ('exact', 'contains', 'fuzzy')),
  reply           text NOT NULL DEFAULT '',
  saved_reply_id  uuid,
  chatbot_id      uuid,
  opt_out         boolean NOT NULL DEFAULT false,
  enabled         boolean NOT NULL DEFAULT true,
  triggered       integer NOT NULL DEFAULT 0,
  position        integer NOT NULL DEFAULT 0,
  updated_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  FOREIGN KEY (organization_id, saved_reply_id) REFERENCES saved_replies (organization_id, id),
  FOREIGN KEY (organization_id, chatbot_id) REFERENCES chatbots (organization_id, id)
);

CREATE TABLE teams (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL,
  member_ids      uuid[] NOT NULL DEFAULT '{}',
  UNIQUE (organization_id, id)
);
CREATE UNIQUE INDEX teams_org_name_key ON teams (organization_id, lower(name));

ALTER TABLE organizations
  ADD CONSTRAINT organizations_fallback_team_fk
  FOREIGN KEY (id, fallback_team_id) REFERENCES teams (organization_id, id);

CREATE TABLE routing_rules (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL,
  enabled         boolean NOT NULL DEFAULT true,
  condition       jsonb NOT NULL,
  target          jsonb NOT NULL,
  matched         integer NOT NULL DEFAULT 0,
  position        integer NOT NULL DEFAULT 0,
  UNIQUE (organization_id, id)
);

CREATE TABLE sequences (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL,
  enabled         boolean NOT NULL DEFAULT false,
  entry           jsonb NOT NULL,
  steps           jsonb NOT NULL DEFAULT '[]'::jsonb,
  exit_on_reply   boolean NOT NULL DEFAULT true,
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id)
);

CREATE TABLE sequence_enrollments (
  organization_id uuid NOT NULL,
  sequence_id     uuid NOT NULL,
  contact_id      uuid NOT NULL,
  enrolled_at     timestamptz NOT NULL DEFAULT now(),
  sent            integer NOT NULL DEFAULT 0,
  shift_ms        bigint NOT NULL DEFAULT 0,
  status          text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed', 'exited')),
  exit_reason     text CHECK (exit_reason IN ('replied', 'opted_out', 'left_audience')),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (organization_id, sequence_id, contact_id),
  FOREIGN KEY (organization_id, sequence_id) REFERENCES sequences (organization_id, id) ON DELETE CASCADE,
  -- A deleted contact isn't an opt-out; their progress is simply removed.
  FOREIGN KEY (organization_id, contact_id) REFERENCES contacts (organization_id, id) ON DELETE CASCADE
);

-- One row per sequence message: claimed before Meta is called, so a step is
-- sent at most once even if the scheduler runs twice.
CREATE TABLE sequence_sends (
  organization_id     uuid NOT NULL,
  sequence_id         uuid NOT NULL,
  contact_id          uuid NOT NULL,
  step                integer NOT NULL,
  status              text NOT NULL DEFAULT 'sending' CHECK (status IN ('sending', 'sent', 'failed')),
  provider_message_id text,
  error               text,
  created_at          timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (organization_id, sequence_id, contact_id, step),
  FOREIGN KEY (organization_id, sequence_id) REFERENCES sequences (organization_id, id) ON DELETE CASCADE
);

-- Loop prevention: one automatic reply per contact per rule per 24 hours.
CREATE TABLE auto_reply_log (
  organization_id uuid NOT NULL,
  contact_id      uuid NOT NULL,
  rule_key        text NOT NULL,
  sent_at         timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (organization_id, contact_id, rule_key, sent_at)
);
CREATE INDEX auto_reply_log_recent_idx ON auto_reply_log (organization_id, contact_id, rule_key, sent_at DESC);
