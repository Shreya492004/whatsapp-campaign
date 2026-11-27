import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { TextField } from "../../../components/common/Fields";
import { Modal } from "../../../components/common/Modal";
import { errorMessage } from "../../../hooks/useAction";
import { matchesSegment } from "../../../services/audience";
import type { Contact, CustomField, Segment, SegmentRule, Tag } from "../../../types/contacts";

interface SegmentFormModalProps {
  open: boolean;
  segment: Segment | null;
  tags: Tag[];
  customFields: CustomField[];
  contacts: Contact[];
  onClose: () => void;
  onSave: (input: { name: string; description: string; rules: SegmentRule[] }) => Promise<void>;
}

export function SegmentFormModal(props: SegmentFormModalProps) {
  return (
    <Modal
      open={props.open}
      title={props.segment ? `Edit ${props.segment.name}` : "New saved list"}
      description="A saved list updates automatically: contacts that match every rule are included."
      onClose={props.onClose}
      variant="wide"
    >
      <SegmentForm {...props} />
    </Modal>
  );
}

function SegmentForm({ segment, tags, customFields, contacts, onClose, onSave }: SegmentFormModalProps) {
  const [name, setName] = useState(segment?.name ?? "");
  const [description, setDescription] = useState(segment?.description ?? "");
  const [rules, setRules] = useState<SegmentRule[]>(segment?.rules ?? [{ kind: "consent", consent: "opted_in" }]);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const matching = contacts.filter((c) => matchesSegment(c, { id: "", name, description, rules, createdAt: "" })).length;

  function changeKind(i: number, kind: SegmentRule["kind"]) {
    const next: SegmentRule =
      kind === "tag"
        ? { kind, tagId: tags[0]?.id ?? "" }
        : kind === "consent"
          ? { kind, consent: "opted_in" }
          : { kind, key: customFields[0]?.key ?? "", value: "" };
    setRules(rules.map((r, j) => (j === i ? next : r)));
  }

  const update = (i: number, rule: SegmentRule) => setRules(rules.map((r, j) => (j === i ? rule : r)));

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave({ name, description, rules });
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      <div className="form-grid">
        <TextField label="List name" value={name} onChange={(e) => setName(e.target.value)} data-autofocus />
        <TextField label="Description (optional)" value={description} onChange={(e) => setDescription(e.target.value)} />
      </div>

      <fieldset className="fieldset">
        <legend className="field-label">Contacts must match all of these rules</legend>
        <div className="stack-sm">
          {rules.map((rule, i) => (
            <div key={i} className="rule-row">
              <select
                className="field-select"
                aria-label={`Rule ${i + 1} type`}
                value={rule.kind}
                onChange={(e) => changeKind(i, e.target.value as SegmentRule["kind"])}
              >
                <option value="tag">Has tag</option>
                <option value="consent">Consent is</option>
                <option value="field" disabled={customFields.length === 0}>
                  Field equals
                </option>
              </select>
              {rule.kind === "tag" && (
                <select className="field-select" aria-label="Tag" value={rule.tagId} onChange={(e) => update(i, { kind: "tag", tagId: e.target.value })}>
                  {tags.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.name}
                    </option>
                  ))}
                </select>
              )}
              {rule.kind === "consent" && (
                <select
                  className="field-select"
                  aria-label="Consent"
                  value={rule.consent}
                  onChange={(e) => update(i, { kind: "consent", consent: e.target.value as "opted_in" })}
                >
                  <option value="opted_in">Opted in</option>
                  <option value="opted_out">Opted out</option>
                  <option value="unknown">No consent</option>
                </select>
              )}
              {rule.kind === "field" && (
                <>
                  <select className="field-select" aria-label="Field" value={rule.key} onChange={(e) => update(i, { ...rule, key: e.target.value })}>
                    {customFields.map((f) => (
                      <option key={f.id} value={f.key}>
                        {f.label}
                      </option>
                    ))}
                  </select>
                  <input className="field-input" aria-label="Value" placeholder="Value" value={rule.value} onChange={(e) => update(i, { ...rule, value: e.target.value })} />
                </>
              )}
              <Button size="sm" variant="ghost" aria-label={`Remove rule ${i + 1}`} onClick={() => setRules(rules.filter((_, j) => j !== i))}>
                Remove
              </Button>
            </div>
          ))}
        </div>
        <Button size="sm" variant="secondary" icon="plus" onClick={() => setRules([...rules, { kind: "tag", tagId: tags[0]?.id ?? "" }])}>
          Add rule
        </Button>
      </fieldset>

      <p className="step-copy">
        <strong>{matching}</strong> contact{matching === 1 ? "" : "s"} match right now.
      </p>

      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}
      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={saving}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          Save list
        </Button>
      </div>
    </form>
  );
}
