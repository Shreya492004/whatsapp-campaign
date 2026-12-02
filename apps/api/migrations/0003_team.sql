-- Phase 2: invitations (types/team.ts Invitation) and in-app notifications
-- (types/settings.ts AppNotification; read endpoints arrive in Phase 10).

CREATE TABLE invitations (
  id                   uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id      uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  -- Normalized like users.email. The id doubles as the unguessable link token
  -- (gen_random_uuid is 122 random bits) and only works for this email.
  email                text NOT NULL CHECK (email = lower(btrim(email)) AND email <> ''),
  role                 text NOT NULL CHECK (role IN ('admin', 'marketer', 'agent', 'viewer')),
  invited_by_member_id uuid,
  invited_by_name      text NOT NULL,
  sent_at              timestamptz NOT NULL DEFAULT now(),
  expires_at           timestamptz NOT NULL,
  status               text NOT NULL DEFAULT 'pending'
                         CHECK (status IN ('pending', 'expired', 'revoked', 'accepted')),
  accepted_member_id   uuid,
  created_at           timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id),
  FOREIGN KEY (organization_id, invited_by_member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE SET NULL (invited_by_member_id),
  FOREIGN KEY (organization_id, accepted_member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE SET NULL (accepted_member_id)
);
-- At most one pending invitation per email per business, even under races.
CREATE UNIQUE INDEX invitations_one_pending ON invitations (organization_id, email)
  WHERE status = 'pending';
CREATE INDEX invitations_org_sent_idx ON invitations (organization_id, sent_at DESC);

CREATE TABLE notifications (
  id              uuid NOT NULL DEFAULT gen_random_uuid() PRIMARY KEY,
  organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
  kind            text NOT NULL CHECK (kind IN ('campaign', 'failed_messages', 'invitation', 'billing', 'system')),
  title           text NOT NULL,
  body            text NOT NULL,
  link            text,
  created_at      timestamptz NOT NULL DEFAULT now(),
  UNIQUE (organization_id, id)
);
CREATE INDEX notifications_org_time_idx ON notifications (organization_id, created_at DESC);

-- AppNotification.readBy: which members have read it.
CREATE TABLE notification_reads (
  organization_id uuid NOT NULL,
  notification_id uuid NOT NULL,
  member_id       uuid NOT NULL,
  read_at         timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (organization_id, notification_id, member_id),
  FOREIGN KEY (organization_id, notification_id)
    REFERENCES notifications (organization_id, id) ON DELETE CASCADE,
  FOREIGN KEY (organization_id, member_id)
    REFERENCES organization_members (organization_id, id) ON DELETE CASCADE
);
