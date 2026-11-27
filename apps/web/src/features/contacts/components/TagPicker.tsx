import { useState } from "react";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { Icon } from "../../../components/icons/Icon";
import { errorMessage } from "../../../hooks/useAction";
import type { Tag } from "../../../types/contacts";

interface TagPickerProps {
  tags: Tag[];
  value: string[];
  canCreate: boolean;
  onChange: (tagIds: string[]) => void;
  onCreate: (name: string) => Promise<Tag>;
}

type Mode = "default" | "tags";

/**
 * Tags for one contact, with a toggle:
 * - Default: the contact is saved without tags and shows as "Default".
 * - Add tag: choose from tags already created, or create a new one here.
 */
export function TagPicker({ tags, value, canCreate, onChange, onCreate }: TagPickerProps) {
  const [mode, setMode] = useState<Mode>(value.length ? "tags" : "default");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const available = tags.filter((t) => !value.includes(t.id));
  const selected = value.map((id) => tags.find((t) => t.id === id)).filter((t): t is Tag => !!t);

  function switchMode(next: Mode) {
    setMode(next);
    setError(null);
    // Default means no tags, so clear any chosen ones.
    if (next === "default") onChange([]);
  }

  async function create() {
    if (!name.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const tag = await onCreate(name);
      onChange([...value, tag.id]);
      setName("");
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <fieldset className="fieldset tag-picker">
      <legend className="field-label">Tags</legend>

      <div className="segmented tag-mode" role="radiogroup" aria-label="Tag option">
        <button type="button" role="radio" aria-checked={mode === "default"} onClick={() => switchMode("default")}>
          Default
        </button>
        <button type="button" role="radio" aria-checked={mode === "tags"} onClick={() => switchMode("tags")}>
          Add tag
        </button>
      </div>

      {mode === "default" ? (
        <p className="muted-note">
          This contact is saved as a <Badge>Default</Badge> contact, with no tags.
        </p>
      ) : (
        <div className="tag-panel">
          <div className="chip-list tag-selected" aria-live="polite">
            {selected.length === 0 ? (
              <span className="muted-note">No tag chosen yet. If you save now, the contact stays Default.</span>
            ) : (
              selected.map((t) => (
                <span key={t.id} className="tag-chip">
                  {t.name}
                  <button type="button" aria-label={`Remove tag ${t.name}`} onClick={() => onChange(value.filter((id) => id !== t.id))}>
                    <Icon name="close" className="tag-chip-icon" />
                  </button>
                </span>
              ))
            )}
          </div>

          {tags.length > 0 && (
            <div className="field">
              <label className="field-label-sm" htmlFor="tag-select">
                Choose from your tags
              </label>
              <select
                id="tag-select"
                className="field-select"
                value=""
                disabled={available.length === 0}
                onChange={(e) => e.target.value && onChange([...value, e.target.value])}
              >
                <option value="">{available.length ? "Select a tag…" : "All tags added"}</option>
                {available.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </select>
            </div>
          )}

          {canCreate && (
            <div className="field">
              <label className="field-label-sm" htmlFor="new-tag-name">
                {tags.length ? "Or create a new tag" : "Create your first tag"}
              </label>
              <div className="inline-form tag-new">
                <input
                  id="new-tag-name"
                  className="field-input"
                  placeholder="e.g. VIP, Wholesale, Newsletter"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      void create();
                    }
                  }}
                />
                <Button size="sm" variant="secondary" icon="plus" loading={busy} disabled={!name.trim()} onClick={create}>
                  Add tag
                </Button>
              </div>
            </div>
          )}
        </div>
      )}
      {error && <span className="field-error">{error}</span>}
    </fieldset>
  );
}
