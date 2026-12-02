-- Phase 3: WhatsApp accounts, the background job queue and webhook intake.

-- types/whatsapp.ts WhatsAppAccount. The Meta access token is stored
-- encrypted (AES-256-GCM, nonce || ciphertext) and never leaves the server.
CREATE TABLE whatsapp_accounts (
  id               uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id  uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  business_name    text NOT NULL,
  display_name     text NOT NULL,
  phone_number     text NOT NULL,
  -- Digits with a leading + (normalizePhone), for duplicate checks.
  phone_e164       text NOT NULL,
  waba_id          text NOT NULL,
  -- Meta's id for the number; a number can only be connected to one business.
  phone_number_id  text NOT NULL UNIQUE,
  status           text NOT NULL CHECK (status IN ('connected', 'pending', 'error')),
  verification     text NOT NULL CHECK (verification IN ('verified', 'pending', 'unverified')),
  quality          text NOT NULL CHECK (quality IN ('high', 'medium', 'low', 'unknown')),
  messaging_limit  text NOT NULL,
  -- Business-initiated messages per second this number may send (campaign pacing).
  send_rate_per_sec integer NOT NULL DEFAULT 20 CHECK (send_rate_per_sec > 0),
  is_default       boolean NOT NULL DEFAULT false,
  connected_at     timestamptz NOT NULL DEFAULT now(),
  connected_by     text NOT NULL,
  last_webhook_at  timestamptz,
  -- ConnectionError { code, message, hint } or null.
  error            jsonb,
  access_token_enc bytea,
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, phone_e164)
);
CREATE UNIQUE INDEX whatsapp_accounts_one_default ON whatsapp_accounts (organization_id)
  WHERE is_default;

-- Background jobs (jobs/queue.rs). Workers claim with FOR UPDATE SKIP LOCKED.
-- `unique_key` makes enqueueing idempotent (e.g. one job per webhook event).
CREATE TABLE jobs (
  id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  kind            text NOT NULL,
  organization_id uuid REFERENCES organizations (id) ON DELETE CASCADE,
  payload         jsonb NOT NULL DEFAULT '{}'::jsonb,
  unique_key      text UNIQUE,
  status          text NOT NULL DEFAULT 'queued'
                    CHECK (status IN ('queued', 'running', 'done', 'failed')),
  attempts        integer NOT NULL DEFAULT 0,
  max_attempts    integer NOT NULL DEFAULT 8 CHECK (max_attempts > 0),
  run_at          timestamptz NOT NULL DEFAULT now(),
  locked_at       timestamptz,
  locked_by       text,
  last_error      text,
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  finished_at     timestamptz
);
CREATE INDEX jobs_due_idx ON jobs (run_at) WHERE status = 'queued';
CREATE INDEX jobs_running_idx ON jobs (locked_at) WHERE status = 'running';

-- Every verified webhook delivery, deduplicated by the provider's own id
-- (a WhatsApp message id or status id, a payment event id).
CREATE TABLE webhook_events (
  id                bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  provider          text NOT NULL CHECK (provider IN ('meta', 'payments')),
  provider_event_id text NOT NULL,
  organization_id   uuid REFERENCES organizations (id) ON DELETE CASCADE,
  event_type        text NOT NULL,
  payload           jsonb NOT NULL,
  received_at       timestamptz NOT NULL DEFAULT now(),
  processed_at      timestamptz,
  UNIQUE (provider, provider_event_id)
);
