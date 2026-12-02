import type { DefaultAction, KeywordAction } from "../types/automation";
import type { SavedReply } from "../types/replies";
import { DAY, ago } from "../utils/time";

export const seedSavedReplies: SavedReply[] = [
  {
    id: "sr1",
    shortcut: "hello",
    title: "Greeting",
    text: "Hi {first_name}! Thanks for reaching out to Demo Company. How can I help you today?",
    createdBy: "Priya Shah",
    updatedAt: ago(20 * DAY),
  },
  {
    id: "sr2",
    shortcut: "price",
    title: "Pricing request",
    text: "Prices depend on quantity and options. Could you tell me which product and how many you need? I'll send a quote right away.",
    createdBy: "Priya Shah",
    updatedAt: ago(12 * DAY),
  },
  {
    id: "sr3",
    shortcut: "delivery",
    title: "Delivery times",
    text: "We deliver Monday to Saturday, usually within 2–4 working days. Sunday delivery is available inside Pune city limits.",
    createdBy: "Sofia Alvarez",
    updatedAt: ago(6 * DAY),
  },
  {
    id: "sr4",
    shortcut: "thanks",
    title: "Closing the chat",
    text: "Glad I could help, {first_name}! Reply here anytime if you need anything else.",
    createdBy: "Sofia Alvarez",
    updatedAt: ago(3 * DAY),
  },
];

export const seedKeywordActions: KeywordAction[] = [
  {
    id: "ka1",
    keywords: ["price", "pricing", "cost"],
    match: "contains",
    reply: "",
    savedReplyId: "sr2",
    enabled: true,
    triggered: 41,
    updatedAt: ago(12 * DAY),
  },
  {
    id: "ka2",
    keywords: ["delivery", "shipping"],
    match: "fuzzy",
    reply: "",
    savedReplyId: "sr3",
    enabled: true,
    triggered: 18,
    updatedAt: ago(6 * DAY),
  },
  {
    id: "ka3",
    keywords: ["stop", "unsubscribe"],
    match: "exact",
    reply: "You've been unsubscribed from our messages.",
    savedReplyId: null,
    optOut: true,
    enabled: true,
    triggered: 3,
    updatedAt: ago(30 * DAY),
  },
];

export const defaultDefaultAction: DefaultAction = {
  enabled: false,
  message: "Thanks for your message! All our agents are busy right now. We'll get back to you as soon as possible.",
  waitMinutes: 10,
  oncePerDay: true,
};
