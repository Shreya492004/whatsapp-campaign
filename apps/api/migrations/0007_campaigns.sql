-- Phase 6: campaigns, their recipients, and per-number send pacing.

-- Campaign pacing: the next moment this number may send another batch.
ALTER TABLE whatsapp_accounts ADD COLUMN next_send_at timestamptz NOT NULL DEFAULT now();

CREATE TABLE campaigns (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  name            text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 200),
  account_id      uuid,
  template_id     uuid,
  -- CampaignAudience { type, tagIds, segmentId }
  audience        jsonb NOT NULL,
  -- Placeholder index -> data source ("contact.name", "field.city").
  variable_map    jsonb NOT NULL DEFAULT '{}'::jsonb,
  scheduled_at    timestamptz,
  timezone        text NOT NULL DEFAULT 'UTC',
  status          text NOT NULL DEFAULT 'draft'
                    CHECK (status IN ('draft', 'scheduled', 'processing', 'completed', 'paused', 'failed', 'cancelled')),
  created_by      text NOT NULL,
  created_at      timestamptz NOT NULL DEFAULT now(),
  started_at      timestamptz,
  completed_at    timestamptz,
  -- Contacts left out for opt-out or missing consent when sending started.
  excluded        integer NOT NULL DEFAULT 0,
  UNIQUE (organization_id, id),
  FOREIGN KEY (organization_id, account_id)
    REFERENCES whatsapp_accounts (organization_id, id) ON DELETE SET NULL (account_id),
  FOREIGN KEY (organization_id, template_id)
    REFERENCES message_templates (organization_id, id) ON DELETE SET NULL (template_id)
);
CREATE INDEX campaigns_org_created_idx ON campaigns (organization_id, created_at DESC);

-- One row per person a campaign reaches. A contact gets the campaign at most
-- once (unique per campaign), and keeps its own name and number for reports
-- even if the contact is deleted later.
CREATE TABLE campaign_recipients (
  id                  uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id     uuid NOT NULL,
  campaign_id         uuid NOT NULL,
  contact_id          uuid,
  name                text NOT NULL,
  phone               text NOT NULL,
  -- `sending` is internal: claimed by a worker, Meta call in flight.
  status              text NOT NULL DEFAULT 'queued'
                        CHECK (status IN ('queued', 'sending', 'sent', 'delivered', 'read', 'failed')),
  error               text,
  -- Template variable values resolved when sending started.
  params              jsonb NOT NULL DEFAULT '[]'::jsonb,
  provider_message_id text UNIQUE,
  sending_at          timestamptz,
  sent_at             timestamptz,
  delivered_at        timestamptz,
  read_at             timestamptz,
  failed_at           timestamptz,
  replied_at          timestamptz,
  updated_at          timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, campaign_id, contact_id),
  FOREIGN KEY (organization_id, campaign_id) REFERENCES campaigns (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, contact_id)
    REFERENCES contacts (organization_id, id) ON DELETE SET NULL (contact_id)
);
CREATE INDEX campaign_recipients_queue_idx ON campaign_recipients (organization_id, campaign_id, status);
CREATE INDEX campaign_recipients_contact_idx ON campaign_recipients (organization_id, contact_id);
