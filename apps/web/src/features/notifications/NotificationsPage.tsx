import { useState } from "react";
import { Link } from "react-router";
import { Button } from "../../components/common/Button";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { Icon, type IconName } from "../../components/icons/Icon";
import { useResource } from "../../hooks/useResource";
import { notificationsService } from "../../services/notificationsService";
import type { NotificationKind } from "../../types/settings";
import type { Actor } from "../../types/team";
import { formatRelative } from "../../utils/format";

const ICONS: Record<NotificationKind, IconName> = {
  campaign: "send",
  failed_messages: "alert",
  invitation: "users",
  billing: "card",
  system: "bell",
};

export function NotificationsPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => notificationsService.list(actor), [actor]);
  const [unreadOnly, setUnreadOnly] = useState(false);

  async function markRead(ids: string[]) {
    await notificationsService.markRead(actor, ids);
    await resource.reload();
  }

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Notifications"]}
        title="Notifications"
        description="Updates about campaigns, invitations, billing and your WhatsApp connection."
        actions={
          resource.data?.some((n) => !n.readBy.includes(actor.id)) && (
            <Button icon="check" onClick={() => markRead(resource.data!.map((n) => n.id))}>
              Mark all as read
            </Button>
          )
        }
      />
      <div className="segmented" role="radiogroup" aria-label="Show">
        <button type="button" role="radio" aria-checked={!unreadOnly} onClick={() => setUnreadOnly(false)}>
          All
        </button>
        <button type="button" role="radio" aria-checked={unreadOnly} onClick={() => setUnreadOnly(true)}>
          Unread
        </button>
      </div>
      <ResourceView resource={resource}>
        {(list) => {
          const rows = list.filter((n) => !unreadOnly || !n.readBy.includes(actor.id));
          return rows.length === 0 ? (
            <EmptyState icon="bell" title="You're all caught up" message="New notifications will appear here." />
          ) : (
            <ul className="notification-list">
              {rows.map((n) => {
                const unread = !n.readBy.includes(actor.id);
                return (
                  <li key={n.id} className={`notification${unread ? " is-unread" : ""}`}>
                    <span className="notification-icon" aria-hidden="true">
                      <Icon name={ICONS[n.kind]} className="btn-icon" />
                    </span>
                    <div className="notification-body">
                      <p className="notification-title">
                        {unread && <span className="visually-hidden">Unread: </span>}
                        {n.title}
                      </p>
                      <p className="muted-note">{n.body}</p>
                      <span className="muted-note">{formatRelative(n.at)}</span>
                    </div>
                    <div className="row">
                      {n.link && actor.role !== "viewer" && (
                        <Link className="btn btn-ghost btn-sm" to={n.link} onClick={() => void markRead([n.id])}>
                          View
                        </Link>
                      )}
                      {unread && (
                        <Button size="sm" variant="ghost" onClick={() => markRead([n.id])}>
                          Mark read
                        </Button>
                      )}
                    </div>
                  </li>
                );
              })}
            </ul>
          );
        }}
      </ResourceView>
    </div>
  );
}
