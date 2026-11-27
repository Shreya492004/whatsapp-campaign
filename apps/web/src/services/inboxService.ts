import { hasPermission } from "../config/permissions";
import { INBOX_LABELS } from "../data/seedInbox";
import type { Contact } from "../types/contacts";
import type { Conversation, ConversationNote, ConversationStatus, InboxView, Message } from "../types/inbox";
import type { Actor, Member } from "../types/team";
import { DAY } from "../utils/time";
import { fillPlaceholders, resolveSource } from "./audience";
import { delay, newId, now, recordAudit, requireActiveSubscription, requirePermission } from "./serviceUtils";
import { db } from "./store";

/** Stand-in for /api/v1/conversations and /api/v1/messages. */

export const SERVICE_WINDOW_MS = DAY;

export interface InboxSnapshot {
  conversations: (Conversation & { contactName: string; contactPhone: string })[];
  members: Member[];
  labels: string[];
}

export interface ThreadSnapshot {
  conversation: Conversation;
  contact: Contact;
  messages: Message[];
  notes: ConversationNote[];
  windowOpen: boolean;
  windowClosesAt: string | null;
}

/** Agents see their own and unassigned conversations; inbox:all sees everything. */
function canSee(actor: Actor, c: Conversation): boolean {
  return hasPermission(actor.role, "inbox:all") || c.assigneeId === actor.id || c.assigneeId === null;
}

function findVisible(actor: Actor, id: string): Conversation {
  const c = db.conversations.find((x) => x.id === id);
  if (!c || !canSee(actor, c)) throw new Error("Conversation not found.");
  return c;
}

function update(id: string, patch: Partial<Conversation>) {
  db.conversations = db.conversations.map((c) => (c.id === id ? { ...c, ...patch } : c));
}

export function windowOpen(c: Conversation, t = Date.now()): boolean {
  return !!c.lastCustomerMessageAt && t - new Date(c.lastCustomerMessageAt).getTime() < SERVICE_WINDOW_MS;
}

function pushMessage(c: Conversation, actor: Actor, text: string, templateName: string | null) {
  const message: Message = {
    id: newId("msg"),
    conversationId: c.id,
    direction: "out",
    text,
    at: now(),
    status: "delivered",
    author: actor.name,
    templateName,
  };
  db.messages = [...db.messages, message];
  const firstResponseMs =
    c.firstResponseMs ?? (c.lastCustomerMessageAt ? Date.now() - new Date(c.lastCustomerMessageAt).getTime() : null);
  update(c.id, {
    lastMessageAt: message.at,
    lastMessagePreview: text,
    firstResponseMs,
    assigneeId: c.assigneeId ?? actor.id,
    status: c.status === "resolved" ? "open" : c.status,
  });
}

export const inboxService = {
  async list(actor: Actor, view: InboxView): Promise<InboxSnapshot> {
    await delay();
    requirePermission(actor, "inbox:view");
    const conversations = db.conversations
      .filter((c) => canSee(actor, c))
      .filter((c) => (view === "history" ? c.status === "resolved" : view === "assigned" ? c.assigneeId === actor.id && c.status !== "resolved" : c.status !== "resolved"))
      .sort((a, b) => b.lastMessageAt.localeCompare(a.lastMessageAt))
      .map((c) => {
        const contact = db.contacts.find((x) => x.id === c.contactId);
        return { ...c, contactName: contact?.name ?? "Unknown contact", contactPhone: contact?.phone ?? "" };
      });
    return {
      conversations: structuredClone(conversations),
      members: structuredClone(db.members.filter((m) => m.status === "active" && ["owner", "admin", "agent"].includes(m.role))),
      labels: INBOX_LABELS,
    };
  },

  async thread(actor: Actor, id: string): Promise<ThreadSnapshot> {
    await delay(150);
    requirePermission(actor, "inbox:view");
    const c = findVisible(actor, id);
    if (c.unread) update(id, { unread: 0 });
    const contact = db.contacts.find((x) => x.id === c.contactId);
    if (!contact) throw new Error("Contact for this conversation was deleted.");
    return {
      conversation: structuredClone({ ...c, unread: 0 }),
      contact: structuredClone(contact),
      messages: structuredClone(db.messages.filter((m) => m.conversationId === id)),
      notes: structuredClone(db.notes.filter((n) => n.conversationId === id)),
      windowOpen: windowOpen(c),
      windowClosesAt: c.lastCustomerMessageAt
        ? new Date(new Date(c.lastCustomerMessageAt).getTime() + SERVICE_WINDOW_MS).toISOString()
        : null,
    };
  },

  async reply(actor: Actor, id: string, text: string): Promise<void> {
    await delay(200);
    requirePermission(actor, "inbox:reply");
    requireActiveSubscription();
    const c = findVisible(actor, id);
    if (!text.trim()) throw new Error("Type a message first.");
    if (!windowOpen(c)) {
      throw new Error("The 24-hour customer service window has closed. Send an approved template instead.");
    }
    pushMessage(c, actor, text.trim(), null);
  },

  async sendTemplate(actor: Actor, id: string, templateId: string): Promise<void> {
    await delay(300);
    requirePermission(actor, "inbox:reply");
    requireActiveSubscription();
    const c = findVisible(actor, id);
    const template = db.templates.find((t) => t.id === templateId && t.status === "approved");
    if (!template) throw new Error("Choose an approved template.");
    const contact = db.contacts.find((x) => x.id === c.contactId);
    if (!contact) throw new Error("Contact not found.");
    if (template.category === "marketing" && contact.consent !== "opted_in") {
      throw new Error("This contact hasn't opted in to marketing messages.");
    }
    const values = Object.fromEntries(template.variables.map((v) => [v.index, resolveSource(contact, v.source, v.sample)]));
    pushMessage(c, actor, fillPlaceholders(template.body, values), template.name);
  },

  async addNote(actor: Actor, id: string, text: string): Promise<void> {
    await delay(150);
    requirePermission(actor, "inbox:view");
    findVisible(actor, id);
    if (!text.trim()) throw new Error("Write a note first.");
    db.notes = [...db.notes, { id: newId("n"), conversationId: id, authorId: actor.id, author: actor.name, text: text.trim(), at: now() }];
  },

  async assign(actor: Actor, id: string, memberId: string | null): Promise<void> {
    await delay(150);
    requirePermission(actor, "inbox:view");
    const c = findVisible(actor, id);
    const selfClaim = memberId === actor.id && c.assigneeId === null;
    if (!hasPermission(actor.role, "inbox:all") && !selfClaim) throw new Error("Only admins can reassign conversations.");
    const member = memberId ? db.members.find((m) => m.id === memberId && m.status === "active") : null;
    if (memberId && !member) throw new Error("That team member isn't active.");
    update(id, { assigneeId: memberId });
    recordAudit(actor, "inbox", member ? `assigned a conversation to ${member.name}` : "unassigned a conversation");
  },

  async setStatus(actor: Actor, id: string, status: ConversationStatus): Promise<void> {
    await delay(150);
    requirePermission(actor, "inbox:reply");
    findVisible(actor, id);
    update(id, { status, resolvedAt: status === "resolved" ? now() : null });
  },

  async setLabels(actor: Actor, id: string, labels: string[]): Promise<void> {
    await delay(100);
    requirePermission(actor, "inbox:reply");
    findVisible(actor, id);
    update(id, { labels });
  },

  async myNotes(actor: Actor): Promise<(ConversationNote & { contactName: string })[]> {
    await delay();
    requirePermission(actor, "inbox:view");
    return structuredClone(
      db.notes
        .filter((n) => n.authorId === actor.id || hasPermission(actor.role, "inbox:all"))
        .map((n) => {
          const c = db.conversations.find((x) => x.id === n.conversationId);
          return { ...n, contactName: db.contacts.find((x) => x.id === c?.contactId)?.name ?? "Unknown" };
        })
        .sort((a, b) => b.at.localeCompare(a.at)),
    );
  },

  /** Per-agent workload; used by My Performance and Analytics. */
  workload(memberIds?: string[]) {
    const members = db.members.filter((m) => (memberIds ? memberIds.includes(m.id) : ["owner", "admin", "agent"].includes(m.role)));
    return members.map((m) => {
      const mine = db.conversations.filter((c) => c.assigneeId === m.id);
      const responded = mine.filter((c) => c.firstResponseMs !== null);
      return {
        memberId: m.id,
        name: m.name,
        assigned: mine.length,
        open: mine.filter((c) => c.status !== "resolved").length,
        resolved: mine.filter((c) => c.status === "resolved").length,
        messagesSent: db.messages.filter((x) => x.direction === "out" && x.author === m.name).length,
        avgFirstResponseMs: responded.length
          ? Math.round(responded.reduce((s, c) => s + (c.firstResponseMs ?? 0), 0) / responded.length)
          : null,
      };
    });
  },
};
