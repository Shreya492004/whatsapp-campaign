import { EmptyState } from "./EmptyState";
import type { AuditEntry } from "../../types/team";
import { formatDate, formatRelative } from "../../utils/format";

interface ActivityLogProps {
  emptyMessage?: string;
  entries: AuditEntry[];
}

/** Audit trail list, newest first. */
export function ActivityLog({ entries, emptyMessage = "Changes made here appear in this list." }: ActivityLogProps) {
  if (entries.length === 0) {
    return <EmptyState icon="clock" title="No activity yet" message={emptyMessage} />;
  }

  return (
    <ol className="activity-list">
      {entries.map((entry) => (
        <li key={entry.id} className="activity-item">
          <span className="activity-dot" aria-hidden="true" />
          <p className="activity-text">
            <strong>{entry.actor}</strong> {entry.action}
          </p>
          <time className="activity-time" dateTime={entry.at} title={formatDate(entry.at)}>
            {formatRelative(entry.at)}
          </time>
        </li>
      ))}
    </ol>
  );
}
