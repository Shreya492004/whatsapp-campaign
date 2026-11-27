import { Button } from "../../../components/common/Button";
import { EmptyState } from "../../../components/common/EmptyState";
import { contactsService, type ContactsSnapshot } from "../../../services/contactsService";
import type { Segment, SegmentRule } from "../../../types/contacts";
import { formatDate } from "../../../utils/format";
import { CONSENT_LABELS } from "./ConsentBadge";

interface SegmentsPanelProps {
  data: ContactsSnapshot;
  canManage: boolean;
  onNew: () => void;
  onEdit: (segment: Segment) => void;
  onDelete: (segment: Segment) => void;
}

export function describeRule(rule: SegmentRule, data: ContactsSnapshot): string {
  switch (rule.kind) {
    case "tag":
      return `Tag is ${data.tags.find((t) => t.id === rule.tagId)?.name ?? "(deleted tag)"}`;
    case "consent":
      return `Consent is ${CONSENT_LABELS[rule.consent].toLowerCase()}`;
    case "field":
      return `${data.customFields.find((f) => f.key === rule.key)?.label ?? rule.key} is "${rule.value}"`;
  }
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
              <ul className="rule-list">
                {s.rules.map((r, i) => (
                  <li key={i}>{describeRule(r, data)}</li>
                ))}
              </ul>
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
