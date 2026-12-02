import { Badge } from "../../../components/common/Badge";
import { Icon } from "../../../components/icons/Icon";
import type { InboxSnapshot } from "../../../services/inboxService";
import type { InboxFilters, QuickView } from "../../../types/inbox";
import { formatRelative } from "../../../utils/format";
import { WaitingBadge } from "./WaitingBadge";

type Row = InboxSnapshot["conversations"][number];

const QUICK_LABELS: Record<QuickView, string> = {
  all: "All",
  unreplied: "Unreplied",
  mentions: "Mentions",
  favorites: "Favorites",
  expired: "Expired",
  last24h: "Last 24h",
  overdue: "Overdue",
  blocked: "Blocked",
};

const QUICK_HINTS: Record<QuickView, string> = {
  all: "Every conversation in this view except blocked ones",
  unreplied: "The customer sent the last message",
  mentions: "Internal notes that @mention you",
  favorites: "Conversations you starred",
  expired: "The 24-hour reply window has closed; only templates can be sent",
  last24h: "Active in the last 24 hours",
  overdue: "Customers waiting longer than the reply target, longest first",
  blocked: "Blocked contacts",
};

interface ConversationListProps {
  rows: Row[];
  quickCounts: Record<QuickView, number>;
  labels: string[];
  filters: InboxFilters;
  selectedId: string | null;
  showAssigneeFilter: boolean;
  memberName: (id: string | null) => string;
  onFilters: (f: InboxFilters) => void;
  onSelect: (id: string) => void;
}

export function ConversationList({ rows, quickCounts, labels, filters, selectedId, showAssigneeFilter, memberName, onFilters, onSelect }: ConversationListProps) {
  return (
    <div className="conv-list">
      <div className="quick-views" role="radiogroup" aria-label="Quick views">
        {(Object.keys(QUICK_LABELS) as QuickView[]).map((q) => (
          <button
            key={q}
            type="button"
            role="radio"
            aria-checked={filters.quick === q}
            aria-describedby={`quick-hint-${q}`}
            className={`quick-chip${filters.quick === q ? " is-on" : ""}`}
            onClick={() => onFilters({ ...filters, quick: q })}
          >
            {QUICK_LABELS[q]}
            <span className="quick-count">{quickCounts[q]}</span>
            <span className="visually-hidden" id={`quick-hint-${q}`}>
              {QUICK_HINTS[q]}
            </span>
          </button>
        ))}
      </div>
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
                  <span className={`conv-name${c.unread ? " is-unread" : ""}`}>
                    {c.favorite && <Icon name="star" className="conv-star" />}
                    {c.contactName}
                  </span>
                  <span className="conv-time">{formatRelative(c.lastMessageAt)}</span>
                </span>
                <span className="conv-preview">{c.lastMessagePreview}</span>
                <span className="conv-meta">
                  {c.unread > 0 && <span className="unread-dot" aria-label={`${c.unread} unread`}>{c.unread}</span>}
                  {c.status === "pending" && <Badge tone="warning">Pending</Badge>}
                  {c.blocked && <Badge tone="danger">Blocked</Badge>}
                  {c.waitingSince && <WaitingBadge since={c.waitingSince} overdue={c.overdue} />}
                  {c.mentionsMe && <Badge tone="brand">@you</Badge>}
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
