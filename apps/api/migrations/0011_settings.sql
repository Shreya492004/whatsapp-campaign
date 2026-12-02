-- Phase 10: business logo, member photos, per-member preferences and
-- notification settings.

ALTER TABLE organizations
  ADD COLUMN logo_file_id uuid,
  ADD CONSTRAINT organizations_logo_fk
    FOREIGN KEY (id, logo_file_id) REFERENCES files (organization_id, id) ON DELETE SET NULL (logo_file_id);

ALTER TABLE organization_members
  ADD COLUMN photo_file_id uuid,
  -- types/settings.ts Preferences; {} = defaults.
  ADD COLUMN preferences jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(preferences) = 'object'),
  -- types/settings.ts NotificationPrefs; {} = defaults.
  ADD COLUMN notification_prefs jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(notification_prefs) = 'object'),
  ADD CONSTRAINT organization_members_photo_fk
    FOREIGN KEY (organization_id, photo_file_id) REFERENCES files (organization_id, id) ON DELETE SET NULL (photo_file_id);
