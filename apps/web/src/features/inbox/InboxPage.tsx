import { useMemo, useState } from "react";
import { Button } from "../../components/common/Button";
import { useNavigate, useSearchParams } from "react-router";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { hasPermission } from "../../config/permissions";
import { usePolling, useResource } from "../../hooks/useResource";
import { inboxService, type InboxRow } from "../../services/inboxService";
import type { InboxFilters, InboxView, QuickView } from "../../types/inbox";
import { DAY } from "../../utils/time";
import type { Actor } from "../../types/team";
import { ConversationList } from "./components/ConversationList";
import { InboxSettingsModal } from "./components/InboxSettingsModal";
import { ThreadView } from "./components/ThreadView";
import "./inbox.css";

const TITLES: Record<InboxView, [title: string, description: string]> = {
  inbox: ["Team Inbox", "Incoming WhatsApp conversations. Assign, reply and resolve them together."],
  assigned: ["Assigned Conversations", "Open conversations assigned to you."],
  history: ["Conversation History", "Resolved conversations. Replying reopens them."],
};

export const QUICK_VIEWS: QuickView[] = ["all", "unreplied", "mentions", "favorites", "expired", "last24h", "overdue", "blocked"];

/** Blocked chats only appear in the Blocked view. */
const QUICK_FILTER: Record<QuickView, (c: InboxRow) => boolean> = {
  all: (c) => !c.blocked,
  unreplied: (c) => !c.blocked && c.lastDirection === "in",
  mentions: (c) => !c.blocked && c.mentionsMe,
  favorites: (c) => !c.blocked && c.favorite,
  expired: (c) => !c.blocked && !c.windowOpen,
  last24h: (c) => !c.blocked && Date.now() - new Date(c.lastMessageAt).getTime() < DAY,
  overdue: (c) => c.overdue,
  blocked: (c) => !!c.blocked,
};

export function InboxPage({ actor, view }: { actor: Actor; view: InboxView }) {
  const resource = useResource(() => inboxService.list(actor, view), [actor, view]);
  const [params, setParams] = useSearchParams();
  const [filters, setFilters] = useState<InboxFilters>({ view, quick: "all", status: "all", assignee: "all", label: "", query: "" });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const navigate = useNavigate();
  usePolling(resource.reload, true, 10_000);
  const selectedId = params.get("c");
  const canAll = hasPermission(actor.role, "inbox:all");
  const [title, description] = actor.role === "agent" && view === "inbox" ? ["My Inbox", "Your conversations plus unassigned ones you can pick up."] : TITLES[view];

  const rows = useMemo(() => {
    const q = filters.query.trim().toLowerCase();
    const matches = (resource.data?.conversations ?? []).filter(
      (c) =>
        QUICK_FILTER[filters.quick](c) &&
        (filters.status === "all" || c.status === filters.status) &&
        (filters.assignee === "all" || (filters.assignee === "me" ? c.assigneeId === actor.id : c.assigneeId === null)) &&
        (!filters.label || c.labels.includes(filters.label)) &&
        (!q || c.contactName.toLowerCase().includes(q) || c.lastMessagePreview.toLowerCase().includes(q)),
    );
    // Longest wait first, so the most urgent chat is at the top.
    return filters.quick === "overdue" ? matches.sort((a, b) => (a.waitingSince ?? "").localeCompare(b.waitingSince ?? "")) : matches;
  }, [resource.data, filters, actor.id]);

  if (!hasPermission(actor.role, "inbox:view")) {
    return <EmptyState icon="lock" title="The inbox is restricted" message="Your role doesn't handle conversations." />;
  }

  return (
    <div className="inbox-page">
      <PageHeader
        breadcrumbs={["Workspace", title]}
        title={title}
        description={description}
        actions={
          canAll &&
          resource.data && (
            <div className="row">
              {/* Owners and admins have no menu entry for resolved chats, where ratings show. */}
              <Button variant="ghost" onClick={() => navigate(view === "history" ? "/app/inbox" : "/app/inbox/history")}>
                {view === "history" ? "Back to inbox" : "Resolved chats"}
              </Button>
              <Button icon="settings" onClick={() => setSettingsOpen(true)}>
                Inbox settings
              </Button>
            </div>
          )
        }
      />
      {canAll && resource.data && (
        <InboxSettingsModal actor={actor} open={settingsOpen} settings={resource.data.settings} onClose={() => setSettingsOpen(false)} onSaved={resource.reload} />
      )}
      <ResourceView resource={resource} loadingLabel="Loading conversations…">
        {(data) => {
          const memberName = (id: string | null) => data.members.find((m) => m.id === id)?.name ?? "Former member";
          const selected = selectedId && data.conversations.some((c) => c.id === selectedId) ? selectedId : null;
          return (
            <div className="inbox">
              <ConversationList
                rows={rows}
                quickCounts={Object.fromEntries(QUICK_VIEWS.map((q) => [q, data.conversations.filter(QUICK_FILTER[q]).length])) as Record<QuickView, number>}
                labels={data.labels}
                filters={filters}
                selectedId={selected}
                showAssigneeFilter={canAll || view === "inbox"}
                memberName={memberName}
                onFilters={setFilters}
                onSelect={(id) => setParams({ c: id })}
              />
              {selected ? (
                <ThreadView key={selected} actor={actor} conversationId={selected} members={data.members} labels={data.labels} onChanged={() => void resource.reload()} />
              ) : (
                <div className="thread-empty">
                  <EmptyState icon="inbox" title="Choose a conversation" message="Select a conversation on the left to read and reply." />
                </div>
              )}
            </div>
          );
        }}
      </ResourceView>
    </div>
  );
}
