import type { WorkflowType } from "../types/automation";

export interface WorkflowField {
  key: string;
  label: string;
  kind: "text" | "textarea" | "time" | "select" | "agent" | "chatbot";
  hint?: string;
  options?: { value: string; label: string }[];
  required?: boolean;
}

export interface WorkflowTypeInfo {
  label: string;
  trigger: string;
  description: string;
  fields: WorkflowField[];
}

/** Form-based automation types from plan §6.7. Multi-step conversations are built as chatbots. */
export const WORKFLOW_TYPES: Record<WorkflowType, WorkflowTypeInfo> = {
  welcome: {
    label: "Welcome response",
    trigger: "A new contact messages you for the first time",
    description: "Greets first-time customers automatically.",
    fields: [
      { key: "message", label: "Welcome message", kind: "textarea", required: true },
      { key: "chatbotId", label: "Then start a chatbot (optional)", kind: "chatbot", hint: "The bot takes over right after the welcome message." },
    ],
  },
  keyword: {
    label: "Keyword reply",
    trigger: "An incoming message contains a keyword",
    description: "Answers common questions like pricing or location.",
    fields: [
      { key: "keywords", label: "Keywords", kind: "text", hint: "Separate with commas. Matching ignores case.", required: true },
      { key: "reply", label: "Reply", kind: "textarea", required: true },
    ],
  },
  business_hours: {
    label: "Business-hours reply",
    trigger: "A message arrives outside business hours",
    description: "Lets customers know when you'll be back.",
    fields: [
      {
        key: "days",
        label: "Open days",
        kind: "select",
        options: [
          { value: "Mon–Fri", label: "Monday to Friday" },
          { value: "Mon–Sat", label: "Monday to Saturday" },
          { value: "Every day", label: "Every day" },
        ],
        required: true,
      },
      { key: "start", label: "Opens at", kind: "time", required: true },
      { key: "end", label: "Closes at", kind: "time", required: true },
      { key: "awayMessage", label: "Away message", kind: "textarea", required: true },
    ],
  },
  assign: {
    label: "Assign conversation",
    trigger: "A new conversation starts",
    description: "Routes new conversations to an agent.",
    fields: [
      {
        key: "strategy",
        label: "Assignment",
        kind: "select",
        options: [
          { value: "round_robin", label: "Round robin across active agents" },
          { value: "specific", label: "Always the same agent" },
        ],
        required: true,
      },
      { key: "agentId", label: "Agent", kind: "agent", hint: "Used when assignment is \"Always the same agent\"." },
    ],
  },
  follow_up: {
    label: "Basic follow-up",
    trigger: "A customer hasn't replied after a set time",
    description: "Sends one follow-up inside the 24-hour window.",
    fields: [
      {
        key: "afterHours",
        label: "Follow up after",
        kind: "select",
        options: [
          { value: "2", label: "2 hours" },
          { value: "6", label: "6 hours" },
          { value: "20", label: "20 hours" },
        ],
        required: true,
      },
      { key: "message", label: "Follow-up message", kind: "textarea", required: true },
    ],
  },
  agent_notify: {
    label: "Agent notification",
    trigger: "A conversation needs attention",
    description: "Alerts agents in-app or by email.",
    fields: [
      {
        key: "event",
        label: "When",
        kind: "select",
        options: [
          { value: "new_conversation", label: "A new conversation is assigned" },
          { value: "unanswered_30m", label: "A conversation is unanswered for 30 minutes" },
        ],
        required: true,
      },
      {
        key: "channel",
        label: "Notify by",
        kind: "select",
        options: [
          { value: "in_app", label: "In-app notification" },
          { value: "email", label: "Email" },
        ],
        required: true,
      },
    ],
  },
};
