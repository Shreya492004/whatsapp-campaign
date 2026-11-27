import { Link } from "react-router";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useResource } from "../../hooks/useResource";
import { inboxService } from "../../services/inboxService";
import type { Actor } from "../../types/team";
import { formatDateTime } from "../../utils/time";
import "./inbox.css";

/** Notes are never sent to customers (plan §6.6). */
export function InternalNotesPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => inboxService.myNotes(actor), [actor]);
  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Workspace", "Internal Notes"]} title="Internal Notes" description="Notes you've left on conversations. Only your team can see them." />
      <ResourceView resource={resource} loadingLabel="Loading notes…">
        {(notes) =>
          notes.length === 0 ? (
            <EmptyState icon="note" title="No notes yet" message="Add an internal note from any conversation in your inbox." />
          ) : (
            <ul className="note-list">
              {notes.map((n) => (
                <li key={n.id} className="panel">
                  <div className="panel-bar">
                    <Link className="member-name" to={`/app/inbox?c=${n.conversationId}`}>
                      {n.contactName}
                    </Link>
                    <span className="muted-note">
                      {n.author} · {formatDateTime(n.at)}
                    </span>
                  </div>
                  <p className="step-copy">{n.text}</p>
                </li>
              ))}
            </ul>
          )
        }
      </ResourceView>
    </div>
  );
}
