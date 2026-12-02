import type { SavedReply } from "../types/replies";
import type { Actor } from "../types/team";
import { api } from "./apiClient";

/** /api/v1/saved-replies. Everyone who uses the inbox can read them; owners and admins manage them. */

export { fillReply } from "./inboxRules";

export interface SavedReplyInput {
  shortcut: string;
  title: string;
  text: string;
}

/** The last list from the API, for the composer's synchronous "/" picker. */
let cache: SavedReply[] | null = null;

export const repliesService = {
  /** Synchronous read for the composer's "/" picker (call `list` to refresh). */
  listNow(): SavedReply[] {
    const list = cache ?? [];
    return structuredClone(list);
  },

  async list(_actor: Actor): Promise<SavedReply[]> {
    cache = await api.get<SavedReply[]>("/saved-replies");
    return structuredClone(cache);
  },

  async save(actor: Actor, input: SavedReplyInput, id?: string): Promise<void> {
    if (id) await api.put(`/saved-replies/${encodeURIComponent(id)}`, input);
    else await api.post("/saved-replies", input);
    await repliesService.list(actor);
  },

  async remove(actor: Actor, id: string): Promise<void> {
    await api.delete(`/saved-replies/${encodeURIComponent(id)}`);
    await repliesService.list(actor);
  },
};

export function resetRepliesCache() {
  cache = null;
}
