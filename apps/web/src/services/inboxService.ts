import type { Contact } from "../types/contacts";
import type { Conversation, ConversationNote, ConversationStatus, InboxSettings, InboxView, Message, RatingScore } from "../types/inbox";
import type { Actor, Member } from "../types/team";
import { api } from "./apiClient";

/**
 * /api/v1/conversations, /inbox/* — the Team Inbox. Messages are sent through
 * Meta on the server; delivery and read receipts arrive by webhook.
 */

export { AUTOMATIC_AUTHOR, SERVICE_WINDOW_MS } from "./inboxRules";
export const DEFAULT_REPLY_TARGET_MINUTES = 30;
export const DEFAULT_RATING_QUESTION = "Thanks for chatting with us. How would you rate our help, from 1 (poor) to 5 (great)?";

/** Whether a rating request was sent; null when ratings are turned off. */
export type RatingOutcome = { sent: boolean; reason: string | null } | null;

export interface InboxRow extends Conversation {
  contactName: string;
  contactPhone: string;
  /** Who sent the latest message; "in" means the customer is waiting for us. */
  lastDirection: "in" | "out" | null;
  favorite: boolean;
  mentionsMe: boolean;
  windowOpen: boolean;
  /** Time of the oldest customer message still without a reply, on open chats. */
  waitingSince: string | null;
  /** The customer has waited longer than the reply target. */
  overdue: boolean;
}

export interface InboxSnapshot {
  conversations: InboxRow[];
  members: Member[];
  labels: string[];
  settings: Required<InboxSettings>;
}

export interface ThreadSnapshot {
  conversation: Conversation;
  contact: Contact;
  messages: Message[];
  notes: ConversationNote[];
  windowOpen: boolean;
  windowClosesAt: string | null;
  waitingSince: string | null;
  overdue: boolean;
  contactConversations: number;
  contactCampaignMessages: number;
}

export interface WorkloadRow {
  withinTargetPercent: number | null;
  ratingCount: number;
  avgRating: number | null;
  memberId: string;
  name: string;
  assigned: number;
  open: number;
  resolved: number;
  messagesSent: number;
  avgFirstResponseMs: number | null;
}

const enc = encodeURIComponent;
const path = (id: string, rest = "") => `/conversations/${enc(id)}${rest}`;

export const inboxService = {
  async list(_actor: Actor, view: InboxView): Promise<InboxSnapshot> {
    return api.get<InboxSnapshot>(`/conversations?view=${view}`);
  },

  async thread(_actor: Actor, id: string): Promise<ThreadSnapshot> {
    return api.get<ThreadSnapshot>(path(id));
  },

  async reply(_actor: Actor, id: string, text: string): Promise<void> {
    await api.post(path(id, "/reply"), { text });
  },

  async sendTemplate(_actor: Actor, id: string, templateId: string): Promise<void> {
    await api.post(path(id, "/template"), { templateId });
  },

  async addNote(_actor: Actor, id: string, text: string): Promise<void> {
    await api.post(path(id, "/notes"), { text });
  },

  async toggleFavorite(_actor: Actor, id: string): Promise<boolean> {
    return (await api.post<{ favorite: boolean }>(path(id, "/favorite"))).favorite;
  },

  async setBlocked(_actor: Actor, id: string, blocked: boolean): Promise<void> {
    await api.post(path(id, "/block"), { blocked });
  },

  async saveSettings(_actor: Actor, patch: Partial<InboxSettings>): Promise<void> {
    await api.patch("/inbox/settings", patch);
  },

  async assign(_actor: Actor, id: string, memberId: string | null): Promise<void> {
    await api.post(path(id, "/assign"), { memberId });
  },

  async setStatus(_actor: Actor, id: string, status: ConversationStatus): Promise<RatingOutcome> {
    return api.post<RatingOutcome>(path(id, "/status"), { status });
  },

  /** Records the customer's 1–5 answer (staff entry). */
  async recordRating(_actor: Actor, id: string, score: RatingScore): Promise<void> {
    await api.post(path(id, "/rating"), { score });
  },

  async setLabels(_actor: Actor, id: string, labels: string[]): Promise<void> {
    await api.put(path(id, "/labels"), { labels });
  },

  async myNotes(_actor: Actor): Promise<(ConversationNote & { contactName: string })[]> {
    return api.get("/conversations/notes/mine");
  },

  /** Per-agent workload; used by My Performance and Analytics. */
  async workload(memberIds?: string[]): Promise<WorkloadRow[]> {
    return api.get<WorkloadRow[]>(memberIds ? `/inbox/workload?members=${memberIds.map(enc).join(",")}` : "/inbox/workload");
  },

  /** Messages the signed-in member sent per day over the last two weeks. */
  async myActivity(): Promise<{ date: string; sent: number }[]> {
    return api.get("/inbox/my-activity");
  },
};
