import { Fragment, useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { TextField } from "../../../components/common/Fields";
import { Modal } from "../../../components/common/Modal";
import { errorMessage } from "../../../hooks/useAction";
import { matchesSegment } from "../../../services/audience";
import { OPERATOR_LABELS, needsValue, operatorsFor, segmentAttributes, type Attribute } from "../../../services/segmentRules";
import type { Contact, CustomField, RuleOperator, Segment, SegmentCondition, Tag } from "../../../types/contacts";
import { CONSENT_LABELS } from "./ConsentBadge";

type Input = { name: string; description: string; groups: Segment["groups"] };

interface SegmentFormModalProps {
  open: boolean;
  segment: Segment | null;
  tags: Tag[];
  customFields: CustomField[];
  contacts: Contact[];
  onClose: () => void;
  onSave: (input: Input) => Promise<void>;
}

export function SegmentFormModal(props: SegmentFormModalProps) {
  return (
    <Modal
      open={props.open}
      title={props.segment ? `Edit ${props.segment.name}` : "New saved list"}
      description="A saved list updates automatically. Conditions in a group are joined with AND; separate groups are joined with OR."
      onClose={props.onClose}
      variant="wide"
    >
      <SegmentForm {...props} />
    </Modal>
  );
}

/** The value a condition starts with when its attribute or operator changes. */
function startValue(attribute: Attribute, tags: Tag[]): string {
  if (attribute.type === "consent") return "opted_in";
  if (attribute.type === "tag") return tags[0]?.id ?? "";
  return "";
}

function SegmentForm({ segment, tags, customFields, contacts, onClose, onSave }: SegmentFormModalProps) {
  const attributes = segmentAttributes(customFields);
  const consent: SegmentCondition = { attribute: "consent", operator: "equals", value: "opted_in" };
  const [name, setName] = useState(segment?.name ?? "");
  const [description, setDescription] = useState(segment?.description ?? "");
  const [groups, setGroups] = useState<Segment["groups"]>(segment?.groups ?? [[consent]]);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const matching = contacts.filter((c) => matchesSegment(c, { id: "", name, description, groups, createdAt: "" })).length;

  /** A fresh condition on the first custom field, or consent when there are none. */
  function blank(): SegmentCondition {
    const field = attributes.find((a) => a.id.startsWith("field."));
    return field ? { attribute: field.id, operator: "equals", value: "" } : { ...consent };
  }

  const setCondition = (g: number, i: number, next: SegmentCondition) =>
    setGroups(groups.map((group, x) => (x === g ? group.map((c, y) => (y === i ? next : c)) : group)));

  // Removing the last condition of a group removes the group.
  const removeCondition = (g: number, i: number) =>
    setGroups(groups.map((group, x) => (x === g ? group.filter((_, y) => y !== i) : group)).filter((group) => group.length > 0));

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave({ name, description, groups });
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
        <legend className="field-label">Contacts are included when</legend>
        {groups.map((group, g) => (
          <Fragment key={g}>
            {g > 0 && (
              <div className="or-divider">
                <span className="logic-tag is-or">OR</span>
              </div>
            )}
            <div className="segment-group" role="group" aria-label={`Condition group ${g + 1}`}>
              {group.map((condition, i) => {
                const attribute = attributes.find((a) => a.id === condition.attribute) ?? attributes[0];
                const label = `Group ${g + 1} condition ${i + 1}`;
                return (
                  <div key={i} className="rule-row">
                    <span className="rule-join">{i > 0 ? <span className="logic-tag">AND</span> : <span className="muted-note">If</span>}</span>
                    <select
                      className="field-select"
                      aria-label={`${label} attribute`}
                      value={condition.attribute}
                      onChange={(e) => {
                        const next = attributes.find((a) => a.id === e.target.value)!;
                        const operator = operatorsFor(next.type).includes(condition.operator) ? condition.operator : "equals";
                        setCondition(g, i, { attribute: next.id, operator, value: startValue(next, tags) });
                      }}
                    >
                      {attributes.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.label}
                        </option>
                      ))}
                    </select>
                    <select
                      className="field-select"
                      aria-label={`${label} operator`}
                      value={condition.operator}
                      onChange={(e) => {
                        const operator = e.target.value as RuleOperator;
                        const value = needsValue(operator) ? condition.value || startValue(attribute, tags) : "";
                        setCondition(g, i, { ...condition, operator, value });
                      }}
                    >
                      {operatorsFor(attribute.type).map((o) => (
                        <option key={o} value={o}>
                          {OPERATOR_LABELS[o]}
                        </option>
                      ))}
                    </select>
                    {!needsValue(condition.operator) ? null : attribute.type === "tag" || attribute.type === "consent" ? (
                      <select className="field-select" aria-label={`${label} value`} value={condition.value} onChange={(e) => setCondition(g, i, { ...condition, value: e.target.value })}>
                        {attribute.type === "tag" ? (
                          <>
                            {tags.length === 0 && <option value="">No tags yet</option>}
                            {tags.map((t) => (
                              <option key={t.id} value={t.id}>
                                {t.name}
                              </option>
                            ))}
                          </>
                        ) : (
                          Object.entries(CONSENT_LABELS).map(([value, text]) => (
                            <option key={value} value={value}>
                              {text}
                            </option>
                          ))
                        )}
                      </select>
                    ) : (
                      <input
                        className="field-input"
                        type={attribute.type === "number" ? "number" : attribute.type === "date" ? "date" : "text"}
                        aria-label={`${label} value`}
                        placeholder="Value"
                        value={condition.value}
                        onChange={(e) => setCondition(g, i, { ...condition, value: e.target.value })}
                      />
                    )}
                    <Button size="sm" variant="ghost" aria-label={`Remove ${label}`} onClick={() => removeCondition(g, i)}>
                      Remove
                    </Button>
                  </div>
                );
              })}
              <Button size="sm" variant="ghost" icon="plus" onClick={() => setGroups(groups.map((x, n) => (n === g ? [...x, blank()] : x)))}>
                Add AND condition
              </Button>
            </div>
          </Fragment>
        ))}
        <div>
          <Button size="sm" variant="secondary" icon="plus" onClick={() => setGroups([...groups, [blank()]])}>
            {groups.length ? "Add OR group" : "Add condition"}
          </Button>
        </div>
      </fieldset>

      <p className="step-copy" aria-live="polite">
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
