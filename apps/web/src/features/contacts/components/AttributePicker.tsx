import { useState, type KeyboardEvent } from "react";
import { Button } from "../../../components/common/Button";
import { Icon } from "../../../components/icons/Icon";
import { errorMessage } from "../../../hooks/useAction";
import type { CustomField, CustomFieldType } from "../../../types/contacts";

interface AttributePickerProps {
  fields: CustomField[];
  /** Values keyed by field key. */
  values: Record<string, string>;
  onChange: (values: Record<string, string>) => void;
  onCreate: (label: string, type: CustomFieldType) => Promise<CustomField>;
}

const NEW = "__new__";
const inputType = (type: CustomFieldType) => (type === "number" ? "number" : type === "date" ? "date" : "text");

/**
 * Custom attributes for one contact. Only the attributes this contact has a
 * value for are shown, as chips. One row adds or updates a value, for an
 * existing attribute or a new one that saved lists can then filter on.
 */
export function AttributePicker({ fields, values, onChange, onCreate }: AttributePickerProps) {
  const [choice, setChoice] = useState("");
  const [label, setLabel] = useState("");
  const [type, setType] = useState<CustomFieldType>("text");
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const isNew = choice === NEW || fields.length === 0;
  const field = isNew ? undefined : fields.find((f) => f.key === choice);
  const filled = fields.filter((f) => values[f.key]);
  const isUpdate = !!field && !!values[field.key];
  const ready = isNew ? !!label.trim() : !!field && !!value.trim();

  function pick(next: string) {
    setChoice(next);
    setError(null);
    setValue(values[next] ?? "");
  }

  function reset() {
    setChoice("");
    setLabel("");
    setValue("");
    setType("text");
  }

  function remove(key: string) {
    const { [key]: _removed, ...rest } = values;
    onChange(rest);
    if (choice === key) setValue("");
  }

  async function add() {
    if (!ready || busy) return;
    setError(null);
    if (field) {
      onChange({ ...values, [field.key]: value.trim() });
      reset();
      return;
    }
    setBusy(true);
    try {
      const created = await onCreate(label, type);
      if (value.trim()) onChange({ ...values, [created.key]: value.trim() });
      reset();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  // Enter adds the attribute instead of submitting the whole contact form.
  function onEnter(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key !== "Enter") return;
    e.preventDefault();
    void add();
  }

  return (
    <fieldset className="fieldset tag-picker">
      <legend className="field-label">Attributes</legend>

      <div className="tag-panel">
        <div className="chip-list tag-selected" aria-live="polite">
          {filled.length === 0 ? (
            <span className="muted-note">No attributes added to this contact yet.</span>
          ) : (
            filled.map((f) => (
              <span key={f.id} className="tag-chip">
                {f.label}: {values[f.key]}
                <button type="button" aria-label={`Remove attribute ${f.label}`} onClick={() => remove(f.key)}>
                  <Icon name="close" className="tag-chip-icon" />
                </button>
              </span>
            ))
          )}
        </div>

        <div className="attribute-new">
          {fields.length > 0 && (
            <select className="field-select attribute-wide" aria-label="Attribute" value={choice} onChange={(e) => pick(e.target.value)}>
              <option value="">Select an attribute…</option>
              {fields.map((f) => (
                <option key={f.id} value={f.key}>
                  {f.label}
                </option>
              ))}
              <option value={NEW}>+ New attribute…</option>
            </select>
          )}
          {isNew && (
            <>
              <input className="field-input" aria-label="New attribute name" placeholder="Name, e.g. Age" value={label} onChange={(e) => setLabel(e.target.value)} onKeyDown={onEnter} />
              <select
                className="field-select"
                aria-label="New attribute type"
                value={type}
                onChange={(e) => {
                  setType(e.target.value as CustomFieldType);
                  setValue("");
                }}
              >
                <option value="text">Text</option>
                <option value="number">Number</option>
                <option value="date">Date</option>
              </select>
            </>
          )}
          {(isNew || field) && (
            <input
              className="field-input attribute-wide"
              aria-label="Attribute value"
              placeholder={isNew ? "Value (optional)" : "Value"}
              type={inputType(field?.type ?? type)}
              value={value}
              onChange={(e) => setValue(e.target.value)}
              onKeyDown={onEnter}
            />
          )}
          <Button size="sm" variant="secondary" icon="plus" loading={busy} disabled={!ready} onClick={add}>
            {isUpdate ? "Update" : "Add attribute"}
          </Button>
        </div>
        <span className="field-hint">Attributes you create can be used in saved-list conditions.</span>
      </div>
      {error && (
        <span className="field-error" role="alert">
          {error}
        </span>
      )}
    </fieldset>
  );
}
