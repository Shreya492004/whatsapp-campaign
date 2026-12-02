-- Zenvora: foundation schema.
--
-- Conventions for every later migration:
-- * Primary keys are UUIDs (gen_random_uuid() is built into PostgreSQL 13+).
--   The frontend treats ids as opaque strings.
-- * Every tenant-owned table has `organization_id uuid NOT NULL`, a
--   UNIQUE (organization_id, id) constraint, and references other tenant rows
--   through composite foreign keys (organization_id, <x>_id), so a row can
--   never point at another business's record.
-- * Timestamps are timestamptz. Tables with updated_at use set_updated_at().

CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
  NEW.updated_at := now();
  RETURN NEW;
END;
$$;

-- One row per business (tenant). Billing, quota and profile columns are added
-- by the phases that own them. Quota checks lock this row (SELECT ... FOR UPDATE).
CREATE TABLE organizations (
  id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  name       text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 120),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TRIGGER organizations_set_updated_at
  BEFORE UPDATE ON organizations
  FOR EACH ROW EXECUTE FUNCTION set_updated_at();
