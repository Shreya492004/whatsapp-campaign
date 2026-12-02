-- Phase 5: WhatsApp message templates (types/templates.ts MessageTemplate).

CREATE TABLE message_templates (
  id                   uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id      uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  -- (PostgreSQL regex repetition counts stop at 255, so the length is checked separately.)
  name                 text NOT NULL CHECK (name ~ '^[a-z0-9_]+$' AND length(name) <= 512),
  language             text NOT NULL,
  category             text NOT NULL CHECK (category IN ('marketing', 'utility', 'authentication')),
  -- The number the template belongs to; kept (as null) if the number is disconnected.
  account_id           uuid,
  header_format        text NOT NULL CHECK (header_format IN ('none', 'text', 'image', 'video', 'document', 'location')),
  header               text NOT NULL DEFAULT '',
  header_media_name    text,
  body                 text NOT NULL DEFAULT '',
  footer               text NOT NULL DEFAULT '',
  buttons              jsonb NOT NULL DEFAULT '[]'::jsonb,
  variables            jsonb NOT NULL DEFAULT '[]'::jsonb,
  auth                 jsonb,
  status               text NOT NULL DEFAULT 'draft'
                         CHECK (status IN ('draft', 'pending', 'approved', 'rejected', 'paused')),
  rejection_reason     text,
  submitted_at         timestamptz,
  -- Meta's id once submitted; status webhooks and syncs match on it.
  provider_template_id text,
  created_at           timestamptz NOT NULL DEFAULT now(),
  updated_at           timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, name, language),
  FOREIGN KEY (organization_id, account_id)
    REFERENCES whatsapp_accounts (organization_id, id) ON DELETE SET NULL (account_id)
);
CREATE INDEX message_templates_org_updated_idx ON message_templates (organization_id, updated_at DESC);
CREATE INDEX message_templates_provider_idx ON message_templates (provider_template_id)
  WHERE provider_template_id IS NOT NULL;
