import type { Chatbot } from "../types/chatbot";
import type { RoutingRule, RoutingSettings, Team } from "../types/routing";
import type { Enrollment, Sequence } from "../types/sequences";
import { DAY, HOUR, ago } from "../utils/time";

/** Sample bot: greets, offers three paths, captures the city for delivery questions, hands off to the team. */
export const seedChatbots: Chatbot[] = [
  {
    id: "bot1",
    name: "Customer support menu",
    description: "Greets customers, answers delivery questions and hands complex cases to the support team.",
    enabled: true,
    trigger: { kind: "keyword", keywords: ["hi", "hello", "menu"] },
    blocks: [
      { id: "b-start", type: "start", x: 40, y: 160, data: {} },
      {
        id: "b-menu",
        type: "buttons",
        x: 330,
        y: 120,
        data: {
          text: "Hi {first_name}! 👋 Welcome to Demo Company. What can we help you with?",
          options: [
            { id: "o-order", label: "Track my order" },
            { id: "o-delivery", label: "Delivery info" },
            { id: "o-agent", label: "Talk to a person" },
          ],
        },
      },
      {
        id: "b-ref",
        type: "question",
        x: 660,
        y: 0,
        data: { text: "Sure! Please send your order reference number (it starts with REF-).", saveTo: "reference_number", validation: "text", retryText: "" },
      },
      { id: "b-ref-ok", type: "message", x: 980, y: 0, data: { text: "Thanks! Order {reference_number} is being prepared and will ship within 2 working days." } },
      {
        id: "b-city",
        type: "question",
        x: 660,
        y: 220,
        data: { text: "Which city should we deliver to?", saveTo: "city", validation: "text", retryText: "" },
      },
      {
        id: "b-pune",
        type: "condition",
        x: 980,
        y: 220,
        data: { subject: "field", tagId: "", fieldKey: "city", operator: "equals", value: "Pune", },
      },
      { id: "b-sunday", type: "message", x: 1300, y: 160, data: { text: "Great news, we deliver in Pune every day, including Sundays." } },
      { id: "b-weekday", type: "message", x: 1300, y: 330, data: { text: "We deliver to {city} Monday to Saturday, usually within 2–4 working days." } },
      { id: "b-handoff", type: "assign", x: 660, y: 440, data: { target: "team", memberId: "", teamId: "team-support", note: "Customer asked for a person from the bot menu." } },
      { id: "b-end", type: "end", x: 1620, y: 220, data: { text: "Anything else? Just type menu to see the options again." } },
    ],
    connections: [
      { id: "c1", from: "b-start", port: "next", to: "b-menu" },
      { id: "c2", from: "b-menu", port: "o-order", to: "b-ref" },
      { id: "c3", from: "b-menu", port: "o-delivery", to: "b-city" },
      { id: "c4", from: "b-menu", port: "o-agent", to: "b-handoff" },
      { id: "c5", from: "b-ref", port: "next", to: "b-ref-ok" },
      { id: "c6", from: "b-city", port: "next", to: "b-pune" },
      { id: "c7", from: "b-pune", port: "yes", to: "b-sunday" },
      { id: "c8", from: "b-pune", port: "no", to: "b-weekday" },
      { id: "c9", from: "b-sunday", port: "next", to: "b-end" },
      { id: "c10", from: "b-weekday", port: "next", to: "b-end" },
      { id: "c11", from: "b-ref-ok", port: "next", to: "b-end" },
    ],
    createdAt: ago(40 * DAY),
    updatedAt: ago(3 * DAY),
    updatedBy: "Priya Shah",
    runs: 312,
    completed: 241,
  },
];

export const seedTeams: Team[] = [
  { id: "team-support", name: "Support", memberIds: ["00000000-0000-4000-8000-000000020004", "00000000-0000-4000-8000-000000020002"] },
  { id: "team-sales", name: "Sales", memberIds: ["00000000-0000-4000-8000-000000020002"] },
];

export const seedRoutingRules: RoutingRule[] = [
  {
    id: "rr1",
    name: "Pricing and bulk orders to Sales",
    enabled: true,
    condition: { kind: "keyword", keywords: ["price", "quote", "bulk", "wholesale"] },
    target: { kind: "team", teamId: "team-sales", strategy: "round_robin" },
    matched: 58,
  },
  {
    id: "rr2",
    name: "Returning customers to Support",
    enabled: true,
    condition: { kind: "field", key: "customer_type", value: "Returning" },
    target: { kind: "team", teamId: "team-support", strategy: "least_busy" },
    matched: 131,
  },
];

export const defaultRoutingSettings: RoutingSettings = { maxOpenPerAgent: 8, fallbackTeamId: "team-support", lastAssigned: {} };

export const seedSequences: Sequence[] = [
  {
    id: "sq1",
    name: "Returning customer win-back",
    enabled: true,
    entry: { kind: "segment", segmentId: "s1" },
    steps: [
      { id: "st1", delay: 0, unit: "minutes", templateId: "tp7" },
      { id: "st2", delay: 2, unit: "days", templateId: "tp2" },
      { id: "st3", delay: 5, unit: "days", templateId: "tp1" },
    ],
    exitOnReply: true,
    createdAt: ago(20 * DAY),
    updatedAt: ago(6 * DAY),
  },
];

/** How long ago sample contacts joined, so the seeded sequence shows people at every step. */
export const SEED_ENROLLED_AGO = [1 * HOUR, 30 * HOUR, 3 * DAY, 4 * DAY, 8 * DAY, 9 * DAY, 12 * DAY];

export function seedEnrollments(sequence: Sequence, contactIds: string[]): Enrollment[] {
  return contactIds.map((contactId, i) => {
    const at = ago(SEED_ENROLLED_AGO[i % SEED_ENROLLED_AGO.length]);
    return { sequenceId: sequence.id, contactId, enrolledAt: at, sent: 0, status: "active", exitReason: null, updatedAt: at };
  });
}
