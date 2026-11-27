import { Badge } from "../../../components/common/Badge";
import { Icon } from "../../../components/icons/Icon";
import type { InboxSnapshot } from "../../../services/inboxService";
import type { InboxFilters } from "../../../types/inbox";
import { formatRelative } from "../../../utils/format";

type Row = InboxSnapshot["conversations"][number];

interface ConversationListProps {
  rows: Row[];
  labels: string[];
  filters: InboxFilters;
  selectedId: string | null;
  showAssigneeFilter: boolean;
  memberName: (id: string | null) => string;
  onFilters: (f: InboxFilters) => void;
  onSelect: (id: string) => void;
}

export function ConversationList({ rows, labels, filters, selectedId, showAssigneeFilter, memberName, onFilters, onSelect }: ConversationListProps) {
  return (
    <div className="conv-list">
      <div className="conv-filters">
        <label className="search-field">
          <Icon name="search" className="btn-icon" />
          <span className="visually-hidden">Search conversations</span>
          <input type="search" placeholder="Search name or message" value={filters.query} onChange={(e) => onFilters({ ...filters, query: e.target.value })} />
        </label>
        <div className="row">
          {filters.view !== "history" && (
            <select className="field-select" aria-label="Status" value={filters.status} onChange={(e) => onFilters({ ...filters, status: e.target.value as InboxFilters["status"] })}>
              <option value="all">Open & pending</option>
              <option value="open">Open</option>
              <option value="pending">Pending</option>
            </select>
          )}
          {showAssigneeFilter && (
            <select className="field-select" aria-label="Assignee" value={filters.assignee} onChange={(e) => onFilters({ ...filters, assignee: e.target.value as InboxFilters["assignee"] })}>
              <option value="all">Everyone</option>
              <option value="me">Mine</option>
              <option value="unassigned">Unassigned</option>
            </select>
          )}
          <select className="field-select" aria-label="Label" value={filters.label} onChange={(e) => onFilters({ ...filters, label: e.target.value })}>
            <option value="">All labels</option>
            {labels.map((l) => (
              <option key={l} value={l}>
                {l}
              </option>
            ))}
          </select>
        </div>
      </div>
      {rows.length === 0 ? (
        <p className="muted-note conv-empty">No conversations match.</p>
      ) : (
        <ul className="conv-items" aria-label="Conversations">
          {rows.map((c) => (
            <li key={c.id}>
              <button type="button" className={`conv-item${c.id === selectedId ? " is-selected" : ""}`} aria-current={c.id === selectedId ? "true" : undefined} onClick={() => onSelect(c.id)}>
                <span className="conv-top">
                  <span className={`conv-name${c.unread ? " is-unread" : ""}`}>{c.contactName}</span>
                  <span className="conv-time">{formatRelative(c.lastMessageAt)}</span>
                </span>
                <span className="conv-preview">{c.lastMessagePreview}</span>
                <span className="conv-meta">
                  {c.unread > 0 && <span className="unread-dot" aria-label={`${c.unread} unread`}>{c.unread}</span>}
                  {c.status === "pending" && <Badge tone="warning">Pending</Badge>}
                  {c.labels.slice(0, 2).map((l) => (
                    <Badge key={l}>{l}</Badge>
                  ))}
                  <span className="muted-note conv-assignee">{c.assigneeId ? memberName(c.assigneeId) : "Unassigned"}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
