import type { Conversation, ConversationNote, Message } from "../types/inbox";
import { DAY, HOUR, MINUTE, ago } from "../utils/time";

type Line = [direction: "in" | "out", text: string, minutesAgo: number, author?: string];

const threads: { conv: Omit<Conversation, "lastMessageAt" | "lastMessagePreview" | "lastCustomerMessageAt">; lines: Line[] }[] = [
  {
    conv: { id: "cv1", contactId: "c1", accountId: "00000000-0000-4000-8000-000000050001", status: "open", assigneeId: "00000000-0000-4000-8000-000000020004", labels: ["Order"], unread: 2, firstResponseMs: 4 * MINUTE, resolvedAt: null },
    lines: [
      ["in", "Hi, I placed order REF-1000 yesterday. Can I change the delivery address?", 95],
      ["out", "Hi Aarav! Yes, we can update it before dispatch. Please share the new address.", 91, "Sofia Alvarez"],
      ["in", "It's 12 Park Street, Pune 411001.", 25],
      ["in", "Also, do you deliver on Sundays?", 20],
    ],
  },
  {
    conv: { id: "cv2", contactId: "c2", accountId: "00000000-0000-4000-8000-000000050001", status: "open", assigneeId: null, labels: ["Lead"], unread: 1, firstResponseMs: null, resolvedAt: null },
    lines: [["in", "Hello, I saw your seasonal offer. What's the price for the large pack?", 62]],
  },
  {
    conv: { id: "cv3", contactId: "c3", accountId: "00000000-0000-4000-8000-000000050001", status: "pending", assigneeId: "00000000-0000-4000-8000-000000020004", labels: ["Payment"], unread: 0, firstResponseMs: 11 * MINUTE, resolvedAt: null },
    lines: [
      ["in", "I paid yesterday but haven't received a receipt.", 330],
      ["out", "Thanks Rohan, I've asked our accounts team to check. I'll update you shortly.", 319, "Sofia Alvarez"],
    ],
  },
  {
    conv: { id: "cv4", contactId: "c4", accountId: "00000000-0000-4000-8000-000000050001", status: "open", assigneeId: "00000000-0000-4000-8000-000000020002", labels: ["Complaint"], unread: 0, firstResponseMs: 6 * MINUTE, resolvedAt: null },
    lines: [
      ["in", "The product I received was damaged. Very disappointed.", 200],
      ["out", "I'm really sorry to hear that, Kavya. Could you share a few photos so we can arrange a replacement?", 194, "Priya Shah"],
      ["in", "Sending them now.", 180],
    ],
  },
  {
    conv: { id: "cv5", contactId: "c5", accountId: "00000000-0000-4000-8000-000000050001", status: "resolved", assigneeId: "00000000-0000-4000-8000-000000020004", labels: ["Appointment"], unread: 0, firstResponseMs: 3 * MINUTE, resolvedAt: ago(1 * DAY), ratings: [{ id: "rt1", askedAt: ago(1 * DAY), agentId: "00000000-0000-4000-8000-000000020004", score: 5, ratedAt: ago(1 * DAY - HOUR) }] },
    lines: [
      ["in", "Can you confirm my appointment time for Friday?", 2 * 24 * 60],
      ["out", "Your appointment is at 11 AM on Friday. Reply here if you need to change it.", 2 * 24 * 60 - 3, "Sofia Alvarez"],
      ["in", "Perfect, thanks!", 2 * 24 * 60 - 10],
    ],
  },
  {
    conv: { id: "cv6", contactId: "c6", accountId: "00000000-0000-4000-8000-000000050001", status: "open", assigneeId: "00000000-0000-4000-8000-000000020004", labels: ["Lead"], unread: 0, firstResponseMs: 15 * MINUTE, resolvedAt: null },
    lines: [
      ["in", "Do you have this product in blue?", 30 * 60],
      ["out", "Yes, it's in stock. Shall I send photos?", 30 * 60 - 15, "Sofia Alvarez"],
    ],
  },
  {
    conv: { id: "cv7", contactId: "c7", accountId: "00000000-0000-4000-8000-000000050002", status: "resolved", assigneeId: "00000000-0000-4000-8000-000000020002", labels: [], unread: 0, firstResponseMs: 22 * MINUTE, resolvedAt: ago(3 * DAY), ratings: [{ id: "rt2", askedAt: ago(3 * DAY), agentId: "00000000-0000-4000-8000-000000020002", score: 4, ratedAt: ago(3 * DAY - HOUR) }] },
    lines: [
      ["in", "Is the support number working?", 4 * 24 * 60],
      ["out", "Yes, this is our support line. How can we help?", 4 * 24 * 60 - 22, "Priya Shah"],
    ],
  },
  {
    conv: { id: "cv8", contactId: "c8", accountId: "00000000-0000-4000-8000-000000050001", status: "pending", assigneeId: null, labels: ["Lead"], unread: 1, firstResponseMs: null, resolvedAt: null },
    lines: [["in", "Please call me about a bulk order for 200 units.", 26 * 60]],
  },
];

export const seedMessages: Message[] = [];
export const seedConversations: Conversation[] = threads.map(({ conv, lines }) => {
  lines.forEach(([direction, text, minutes, author], i) => {
    seedMessages.push({
      id: `${conv.id}-m${i}`,
      conversationId: conv.id,
      direction,
      text,
      at: ago(minutes * MINUTE),
      status: direction === "out" ? "read" : null,
      author: author ?? null,
      templateName: null,
    });
  });
  const last = lines[lines.length - 1];
  const lastIn = [...lines].reverse().find((l) => l[0] === "in");
  return {
    ...conv,
    lastMessageAt: ago(last[2] * MINUTE),
    lastMessagePreview: last[1],
    lastCustomerMessageAt: lastIn ? ago(lastIn[2] * MINUTE) : null,
  };
});

export const seedNotes: ConversationNote[] = [
  { id: "n1", conversationId: "cv1", authorId: "00000000-0000-4000-8000-000000020004", author: "Sofia Alvarez", text: "Sunday delivery is available only in Pune city limits. Confirm his pincode.", at: ago(18 * MINUTE) },
  { id: "n2", conversationId: "cv4", authorId: "00000000-0000-4000-8000-000000020002", author: "Priya Shah", text: "Escalated to the quality team. Offer a replacement or refund if photos confirm the damage.", at: ago(2 * HOUR) },
  { id: "n3", conversationId: "cv3", authorId: "00000000-0000-4000-8000-000000020004", author: "Sofia Alvarez", text: "Accounts confirmed payment received. Receipt will be emailed today.", at: ago(4 * HOUR) },
];

export const INBOX_LABELS = ["Order", "Lead", "Payment", "Complaint", "Appointment", "Follow-up"];
