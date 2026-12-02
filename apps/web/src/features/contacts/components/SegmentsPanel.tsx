import { Button } from "../../../components/common/Button";
import { EmptyState } from "../../../components/common/EmptyState";
import { contactsService, type ContactsSnapshot } from "../../../services/contactsService";
import { OPERATOR_LABELS, needsValue, segmentAttributes } from "../../../services/segmentRules";
import type { ConsentStatus, Segment, SegmentCondition } from "../../../types/contacts";
import { formatDate } from "../../../utils/format";
import { CONSENT_LABELS } from "./ConsentBadge";

interface SegmentsPanelProps {
  data: ContactsSnapshot;
  canManage: boolean;
  onNew: () => void;
  onEdit: (segment: Segment) => void;
  onDelete: (segment: Segment) => void;
}

export function describeCondition(condition: SegmentCondition, data: ContactsSnapshot): string {
  const attribute = segmentAttributes(data.customFields).find((a) => a.id === condition.attribute);
  const text = `${attribute?.label ?? "(deleted field)"} ${OPERATOR_LABELS[condition.operator].toLowerCase()}`;
  if (!needsValue(condition.operator)) return text;
  if (condition.attribute === "tag") return `${text} ${data.tags.find((t) => t.id === condition.value)?.name ?? "(deleted tag)"}`;
  if (condition.attribute === "consent") return `${text} ${CONSENT_LABELS[condition.value as ConsentStatus]?.toLowerCase() ?? condition.value}`;
  return `${text} "${condition.value}"`;
}

export function SegmentsPanel({ data, canManage, onNew, onEdit, onDelete }: SegmentsPanelProps) {
  const { segments, limits } = data;
  const atLimit = limits.segments !== null && segments.length >= limits.segments;

  return (
    <div className="stack">
      <div className="panel-bar">
        <p className="muted-note">
          {segments.length} of {limits.segments ?? "unlimited"} saved lists used on the {data.planName} plan.
        </p>
        {canManage && (
          <Button variant="primary" icon="plus" onClick={onNew} disabled={atLimit} title={atLimit ? "Saved list limit reached" : undefined}>
            New list
          </Button>
        )}
      </div>
      {segments.length === 0 ? (
        <EmptyState icon="list" title="No saved lists yet" message="Saved lists group contacts by tags, consent or custom fields, ready to use as a campaign audience." />
      ) : (
        <div className="card-grid">
          {segments.map((s) => (
            <article key={s.id} className="panel">
              <header className="panel-head">
                <div>
                  <h3 className="panel-title">{s.name}</h3>
                  {s.description && <p className="muted-note">{s.description}</p>}
                </div>
                <span className="big-number">{contactsService.segmentCount(s, data.contacts)}</span>
              </header>
              <div className="segment-summary">
                {s.groups.map((group, g) => (
                  <div key={g}>
                    {g > 0 && <span className="logic-tag is-or">OR</span>}
                    <ul className="rule-list">
                      {group.map((c, i) => (
                        <li key={i}>
                          {i > 0 && <span className="logic-tag">AND</span>} {describeCondition(c, data)}
                        </li>
                      ))}
                    </ul>
                  </div>
                ))}
              </div>
              <footer className="panel-foot">
                <span className="muted-note">Created {formatDate(s.createdAt)}</span>
                {canManage && (
                  <span className="row">
                    <Button size="sm" variant="ghost" onClick={() => onEdit(s)}>
                      Edit
                    </Button>
                    <Button size="sm" variant="ghost" className="btn-text-danger" onClick={() => onDelete(s)}>
                      Delete
                    </Button>
                  </span>
                )}
              </footer>
            </article>
          ))}
        </div>
      )}
    </div>
  );
}
