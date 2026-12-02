-- Phase 7: Team Inbox — conversations, messages, notes with mentions,
-- favorites, satisfaction ratings, saved replies and inbox settings.

-- types/inbox.ts InboxSettings (mask_phones_for_agents was added in 0005).
ALTER TABLE organizations
  ADD COLUMN reply_target_minutes integer DEFAULT 30
    CHECK (reply_target_minutes IS NULL OR reply_target_minutes BETWEEN 1 AND 10080),
  ADD COLUMN rating_enabled boolean NOT NULL DEFAULT false,
  ADD COLUMN rating_question text NOT NULL
    DEFAULT 'Thanks for chatting with us. How would you rate our help, from 1 (poor) to 5 (great)?';

CREATE TABLE conversations (
  id                       uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id          uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  contact_id               uuid NOT NULL,
  account_id               uuid,
  status                   text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'pending', 'resolved')),
  assignee_member_id       uuid,
  labels                   text[] NOT NULL DEFAULT '{}',
  unread                   integer NOT NULL DEFAULT 0 CHECK (unread >= 0),
  last_message_at          timestamptz NOT NULL DEFAULT now(),
  last_message_preview     text NOT NULL DEFAULT '',
  -- Free-form replies are allowed for 24h after this (Meta customer service window).
  last_customer_message_at timestamptz,
  first_response_ms        bigint,
  resolved_at              timestamptz,
  blocked                  boolean NOT NULL DEFAULT false,
  created_at               timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  -- Their chats go with a deleted contact.
  FOREIGN KEY (organization_id, contact_id) REFERENCES contacts (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, account_id)
    REFERENCES whatsapp_accounts (organization_id, id) ON DELETE SET NULL (account_id),
  -- A removed member's chats become unassigned.
  FOREIGN KEY (organization_id, assignee_member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE SET NULL (assignee_member_id)
);
CREATE INDEX conversations_org_last_idx ON conversations (organization_id, last_message_at DESC);
CREATE INDEX conversations_contact_idx ON conversations (organization_id, contact_id);

CREATE TABLE messages (
  id                  uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id     uuid NOT NULL,
  conversation_id     uuid NOT NULL,
  direction           text NOT NULL CHECK (direction IN ('in', 'out')),
  text                text NOT NULL,
  at                  timestamptz NOT NULL DEFAULT now(),
  -- Delivery status of outgoing messages; null for incoming ones.
  status              text CHECK (status IN ('sent', 'delivered', 'read', 'failed')),
  error               text,
  author              text,
  author_member_id    uuid,
  template_name       text,
  provider_message_id text UNIQUE,
  UNIQUE (organization_id, id),
  FOREIGN KEY (organization_id, conversation_id) REFERENCES conversations (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, author_member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE SET NULL (author_member_id)
);
CREATE INDEX messages_conversation_idx ON messages (organization_id, conversation_id, at);

CREATE TABLE conversation_notes (
  id               uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id  uuid NOT NULL,
  conversation_id  uuid NOT NULL,
  author_member_id uuid,
  author           text NOT NULL,
  text             text NOT NULL,
  at               timestamptz NOT NULL DEFAULT now(),
  -- Member ids @mentioned in the note.
  mentions         uuid[] NOT NULL DEFAULT '{}',
  UNIQUE (organization_id, id),
  FOREIGN KEY (organization_id, conversation_id) REFERENCES conversations (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, author_member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE SET NULL (author_member_id)
);
CREATE INDEX conversation_notes_conv_idx ON conversation_notes (organization_id, conversation_id, at);

CREATE TABLE conversation_favorites (
  organization_id uuid NOT NULL,
  conversation_id uuid NOT NULL,
  member_id       uuid NOT NULL,
  PRIMARY KEY (organization_id, conversation_id, member_id),
  FOREIGN KEY (organization_id, conversation_id) REFERENCES conversations (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, member_id) REFERENCES organization_members (organization_id, id) ON DELETE CASCADE
);

CREATE TABLE conversation_ratings (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL,
  conversation_id uuid NOT NULL,
  asked_at        timestamptz NOT NULL DEFAULT now(),
  -- The team member the rating is credited to.
  agent_member_id uuid,
  score           smallint CHECK (score BETWEEN 1 AND 5),
  rated_at        timestamptz,
  UNIQUE (organization_id, id),
  FOREIGN KEY (organization_id, conversation_id) REFERENCES conversations (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, agent_member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE SET NULL (agent_member_id)
);

CREATE TABLE saved_replies (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  shortcut        text NOT NULL CHECK (shortcut ~ '^[a-z0-9][a-z0-9-]{0,23}$'),
  title           text NOT NULL,
  text            text NOT NULL CHECK (length(text) <= 4096),
  created_by      text NOT NULL,
  updated_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  UNIQUE (organization_id, shortcut)
);
