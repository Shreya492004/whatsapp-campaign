import { useMemo, useState } from "react";
import { useSearchParams } from "react-router";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { hasPermission } from "../../config/permissions";
import { usePolling, useResource } from "../../hooks/useResource";
import { inboxService } from "../../services/inboxService";
import type { InboxFilters, InboxView } from "../../types/inbox";
import type { Actor } from "../../types/team";
import { ConversationList } from "./components/ConversationList";
import { ThreadView } from "./components/ThreadView";
import "./inbox.css";

const TITLES: Record<InboxView, [title: string, description: string]> = {
  inbox: ["Team Inbox", "Incoming WhatsApp conversations. Assign, reply and resolve them together."],
  assigned: ["Assigned Conversations", "Open conversations assigned to you."],
  history: ["Conversation History", "Resolved conversations. Replying reopens them."],
};

export function InboxPage({ actor, view }: { actor: Actor; view: InboxView }) {
  const resource = useResource(() => inboxService.list(actor, view), [actor, view]);
  const [params, setParams] = useSearchParams();
  const [filters, setFilters] = useState<InboxFilters>({ view, status: "all", assignee: "all", label: "", query: "" });
  usePolling(resource.reload, true, 10_000);
  const selectedId = params.get("c");
  const canAll = hasPermission(actor.role, "inbox:all");
  const [title, description] = actor.role === "agent" && view === "inbox" ? ["My Inbox", "Your conversations plus unassigned ones you can pick up."] : TITLES[view];

  const rows = useMemo(() => {
    const q = filters.query.trim().toLowerCase();
    return (resource.data?.conversations ?? []).filter(
      (c) =>
        (filters.status === "all" || c.status === filters.status) &&
        (filters.assignee === "all" || (filters.assignee === "me" ? c.assigneeId === actor.id : c.assigneeId === null)) &&
        (!filters.label || c.labels.includes(filters.label)) &&
        (!q || c.contactName.toLowerCase().includes(q) || c.lastMessagePreview.toLowerCase().includes(q)),
    );
  }, [resource.data, filters, actor.id]);

  if (!hasPermission(actor.role, "inbox:view")) {
    return <EmptyState icon="lock" title="The inbox is restricted" message="Your role doesn't handle conversations." />;
  }

  return (
    <div className="inbox-page">
      <PageHeader breadcrumbs={["Workspace", title]} title={title} description={description} />
      <ResourceView resource={resource} loadingLabel="Loading conversations…">
        {(data) => {
          const memberName = (id: string | null) => data.members.find((m) => m.id === id)?.name ?? "Former member";
          const selected = selectedId && data.conversations.some((c) => c.id === selectedId) ? selectedId : null;
          return (
            <div className="inbox">
              <ConversationList
                rows={rows}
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
