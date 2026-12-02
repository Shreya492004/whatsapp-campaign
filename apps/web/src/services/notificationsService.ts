import type { AppNotification } from "../types/settings";
import type { Actor } from "../types/team";
import { api } from "./apiClient";

/**
 * /api/v1/notifications. The server picks what each role receives and drops
 * kinds the member turned off in the app (emails follow their settings too).
 */

let cache: AppNotification[] = [];

export const notificationsService = {
  async list(_actor: Actor): Promise<AppNotification[]> {
    cache = await api.get<AppNotification[]>("/notifications");
    return structuredClone(cache);
  },

  /** From the last list (the layout refreshes it). */
  unreadCount(actor: Actor): number {
    return cache.filter((n) => !n.readBy.includes(actor.id)).length;
  },

  async markRead(actor: Actor, ids: string[]): Promise<void> {
    await api.post("/notifications/read", { ids });
    cache = cache.map((n) => (ids.includes(n.id) && !n.readBy.includes(actor.id) ? { ...n, readBy: [...n.readBy, actor.id] } : n));
  },
};
