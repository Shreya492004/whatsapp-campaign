-- Phase 4: contacts, tags, custom fields, saved lists (segments), consent,
-- and CSV import/export runs.

-- Inbox setting used by phone masking (serviceUtils.ts phoneHidden).
ALTER TABLE organizations
  ADD COLUMN mask_phones_for_agents boolean NOT NULL DEFAULT false;

CREATE TABLE contacts (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 200),
  -- E.164 (normalizePhone), unique per business.
  phone           text NOT NULL CHECK (phone ~ '^\+[1-9][0-9]{7,14}$'),
  email           text,
  -- Custom-field values keyed by custom_fields.key.
  fields          jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(fields) = 'object'),
  consent         text NOT NULL CHECK (consent IN ('opted_in', 'opted_out', 'unknown')),
  consent_source  text,
  consent_at      timestamptz,
  opted_out_at    timestamptz,
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  last_message_at timestamptz,
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, phone)
);
CREATE INDEX contacts_org_created_idx ON contacts (organization_id, created_at DESC);

CREATE TABLE tags (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 80),
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id)
);
CREATE UNIQUE INDEX tags_org_name_key ON tags (organization_id, lower(name));

CREATE TABLE contact_tags (
  organization_id uuid NOT NULL,
  contact_id      uuid NOT NULL,
  tag_id          uuid NOT NULL,
  added_at        timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (organization_id, contact_id, tag_id),
  FOREIGN KEY (organization_id, contact_id) REFERENCES contacts (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, tag_id) REFERENCES tags (organization_id, id) ON DELETE CASCADE
);
CREATE INDEX contact_tags_tag_idx ON contact_tags (organization_id, tag_id);

CREATE TABLE custom_fields (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  key             text NOT NULL CHECK (key ~ '^[a-z0-9_]+$'),
  label           text NOT NULL,
  type            text NOT NULL CHECK (type IN ('text', 'number', 'date')),
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, key)
);

CREATE TABLE segments (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL,
  description     text NOT NULL DEFAULT '',
  -- SegmentCondition[][]: AND within a group, OR between groups.
  groups          jsonb NOT NULL CHECK (jsonb_typeof(groups) = 'array'),
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id)
);

-- One CSV import, processed by the `contacts.import` job.
CREATE TABLE contact_imports (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  status          text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
  rows            jsonb NOT NULL,
  consent_source  text NOT NULL,
  file_bytes      bigint NOT NULL DEFAULT 0 CHECK (file_bytes >= 0),
  created_count   integer,
  skipped_count   integer,
  error           text,
  actor_member_id uuid,
  actor_name      text NOT NULL,
  created_at      timestamptz NOT NULL DEFAULT now(),
  finished_at     timestamptz,
  UNIQUE (organization_id, id)
);

-- One CSV export, built by the `contacts.export` job.
CREATE TABLE contact_exports (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  status          text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
  contact_ids     jsonb NOT NULL,
  csv             text,
  row_count       integer,
  truncated       boolean,
  error           text,
  actor_member_id uuid,
  actor_name      text NOT NULL,
  created_at      timestamptz NOT NULL DEFAULT now(),
  finished_at     timestamptz,
  UNIQUE (organization_id, id)
);
