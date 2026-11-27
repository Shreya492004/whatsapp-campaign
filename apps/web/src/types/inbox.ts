export type ConversationStatus = "open" | "pending" | "resolved";
export type DeliveryStatus = "sent" | "delivered" | "read" | "failed";

export interface Message {
  id: string;
  conversationId: string;
  direction: "in" | "out";
  text: string;
  at: string;
  /** Delivery status for outgoing messages. */
  status: DeliveryStatus | null;
  author: string | null;
  templateName: string | null;
}

export interface ConversationNote {
  id: string;
  conversationId: string;
  authorId: string;
  author: string;
  text: string;
  at: string;
}

export interface Conversation {
  id: string;
  contactId: string;
  accountId: string;
  status: ConversationStatus;
  assigneeId: string | null;
  labels: string[];
  unread: number;
  lastMessageAt: string;
  lastMessagePreview: string;
  /** Free-form replies are allowed for 24h after this (Meta customer service window). */
  lastCustomerMessageAt: string | null;
  firstResponseMs: number | null;
  resolvedAt: string | null;
}

export type InboxView = "inbox" | "assigned" | "history";

export interface InboxFilters {
  view: InboxView;
  status: ConversationStatus | "all";
  assignee: "all" | "me" | "unassigned";
  label: string;
  query: string;
}
