import type { AppNotification, NotificationKind } from "../types/settings";
import type { Actor } from "../types/team";
import { delay } from "./serviceUtils";
import { db } from "./store";

/** Which roles receive which kinds of notifications. */
const AUDIENCE: Record<NotificationKind, Actor["role"][]> = {
  campaign: ["owner", "admin", "marketer"],
  failed_messages: ["owner", "admin", "marketer"],
  invitation: ["owner", "admin"],
  billing: ["owner", "admin"],
  system: ["owner", "admin", "marketer", "agent", "viewer"],
};

function visibleTo(actor: Actor): AppNotification[] {
  return db.notifications.filter((n) => AUDIENCE[n.kind].includes(actor.role));
}

export const notificationsService = {
  async list(actor: Actor): Promise<AppNotification[]> {
    await delay();
    return structuredClone(visibleTo(actor));
  },

  unreadCount(actor: Actor): number {
    return visibleTo(actor).filter((n) => !n.readBy.includes(actor.id)).length;
  },

  async markRead(actor: Actor, ids: string[]): Promise<void> {
    await delay(100);
    db.notifications = db.notifications.map((n) =>
      ids.includes(n.id) && !n.readBy.includes(actor.id) ? { ...n, readBy: [...n.readBy, actor.id] } : n,
    );
  },
};
