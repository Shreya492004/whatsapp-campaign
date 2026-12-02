-- Phase 9: payments (checkouts, verified provider events, invoices) and
-- uploaded files counted against the plan's storage.

-- A payment the business started. The plan, cycle and amount are fixed here
-- by the server; the provider's webhook only says whether it was paid.
CREATE TABLE payment_checkouts (
  id                   uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id      uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  purpose              text NOT NULL CHECK (purpose IN ('plan_change', 'invoice_retry')),
  plan_id              text NOT NULL CHECK (plan_id IN ('starter', 'growth', 'pro', 'enterprise')),
  cycle                text NOT NULL CHECK (cycle IN ('monthly', 'yearly')),
  amount               bigint NOT NULL CHECK (amount >= 0),
  invoice_id           uuid,
  status               text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'succeeded', 'failed')),
  provider_ref         text NOT NULL UNIQUE,
  created_by_member_id uuid,
  created_by_name      text NOT NULL,
  created_at           timestamptz NOT NULL DEFAULT now(),
  completed_at         timestamptz,
  UNIQUE (organization_id, id)
);

CREATE TABLE invoices (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  number          text NOT NULL,
  issued_at       timestamptz NOT NULL DEFAULT now(),
  description     text NOT NULL,
  amount          bigint NOT NULL CHECK (amount >= 0),
  status          text NOT NULL CHECK (status IN ('paid', 'failed', 'refunded')),
  checkout_id     uuid,
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, number),
  FOREIGN KEY (organization_id, checkout_id) REFERENCES payment_checkouts (organization_id, id) ON DELETE SET NULL (checkout_id)
);
CREATE INDEX invoices_org_issued_idx ON invoices (organization_id, issued_at DESC);

ALTER TABLE payment_checkouts
  ADD CONSTRAINT payment_checkouts_invoice_fk
  FOREIGN KEY (organization_id, invoice_id) REFERENCES invoices (organization_id, id) ON DELETE SET NULL (invoice_id);

-- Every verified provider event, once (dedupe by the provider's event id).
CREATE TABLE payment_events (
  id                bigserial PRIMARY KEY,
  provider_event_id text NOT NULL UNIQUE,
  organization_id   uuid REFERENCES organizations (id) ON DELETE CASCADE,
  type              text NOT NULL,
  amount            bigint,
  outcome           text NOT NULL,
  payload           jsonb NOT NULL,
  received_at       timestamptz NOT NULL DEFAULT now()
);

-- Uploaded files. The storage key never contains the uploader's file name.
CREATE TABLE files (
  id                   uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id      uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  purpose              text NOT NULL CHECK (purpose IN ('logo', 'photo', 'media')),
  storage_key          text NOT NULL UNIQUE,
  content_type         text NOT NULL,
  bytes                bigint NOT NULL CHECK (bytes > 0),
  status               text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'stored')),
  created_by_member_id uuid,
  created_at           timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id)
);
