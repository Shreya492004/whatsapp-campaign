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
  /** Member ids @mentioned in the note. */
  mentions?: string[];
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
  /** Member ids who starred this conversation. */
  favoriteBy?: string[];
  /** Blocked chats are hidden from normal views and can't be replied to. */
  blocked?: boolean;
  /** Satisfaction rating requests, oldest first. */
  ratings?: Rating[];
}

export type RatingScore = 1 | 2 | 3 | 4 | 5;

export interface Rating {
  id: string;
  askedAt: string;
  /** The team member the rating is credited to. */
  agentId: string;
  /** Null until the customer answers. */
  score: RatingScore | null;
  ratedAt: string | null;
}

export type InboxView = "inbox" | "assigned" | "history";

/** Quick views shown above the conversation list. */
export type QuickView = "all" | "unreplied" | "mentions" | "favorites" | "expired" | "last24h" | "overdue" | "blocked";

export interface InboxSettings {
  /** Hide customers' phone numbers from agents (owners and admins still see them). */
  maskPhonesForAgents: boolean;
  /** Minutes a customer may wait for a reply. Missing means the default; null turns it off. */
  replyTargetMinutes?: number | null;
  /** Ask customers for a 1–5 rating when a chat is resolved. */
  ratingEnabled?: boolean;
  ratingQuestion?: string;
}

export interface InboxFilters {
  view: InboxView;
  quick: QuickView;
  status: ConversationStatus | "all";
  assignee: "all" | "me" | "unassigned";
  label: string;
  query: string;
}
