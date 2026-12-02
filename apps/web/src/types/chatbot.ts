/**
 * A chatbot is a graph of blocks joined by connections. Each block has named
 * output ports ("next", "yes"/"no", or one per button/list option) and one
 * input. The fixed start block is where every conversation begins.
 */

export type BlockType =
  | "start"
  | "message"
  | "question"
  | "buttons"
  | "list"
  | "condition"
  | "tag"
  | "set_field"
  | "assign"
  | "wait"
  | "end";

export type AnswerValidation = "text" | "number" | "email" | "date";

export interface ChoiceOption {
  id: string;
  label: string;
}

export interface BlockDataMap {
  start: Record<string, never>;
  message: { text: string };
  /** Saves the answer to "name", "email" or a custom field key. */
  question: { text: string; saveTo: string; validation: AnswerValidation; retryText: string };
  /** WhatsApp reply buttons: up to 3, 20 characters each. */
  buttons: { text: string; options: ChoiceOption[] };
  /** WhatsApp list message: up to 10 rows, 24 characters each. */
  list: { text: string; buttonLabel: string; options: ChoiceOption[] };
  condition: { subject: "tag" | "field"; tagId: string; fieldKey: string; operator: "equals" | "contains" | "is_set"; value: string };
  tag: { action: "add" | "remove"; tagId: string };
  set_field: { fieldKey: string; value: string };
  assign: { target: "agent" | "team"; memberId: string; teamId: string; note: string };
  wait: { minutes: number };
  end: { text: string };
}

export type Block = { [K in BlockType]: { id: string; type: K; x: number; y: number; data: BlockDataMap[K] } }[BlockType];

export interface BlockConnection {
  id: string;
  from: string;
  /** Output port on the source block: "next", "yes", "no" or an option id. */
  port: string;
  to: string;
}

export type ChatbotTrigger = { kind: "keyword"; keywords: string[] } | { kind: "manual" };

export interface Chatbot {
  id: string;
  name: string;
  description: string;
  enabled: boolean;
  trigger: ChatbotTrigger;
  blocks: Block[];
  connections: BlockConnection[];
  createdAt: string;
  updatedAt: string;
  updatedBy: string;
  /** Conversations that entered the bot / reached an end or hand-off. */
  runs: number;
  completed: number;
}

export interface BotIssue {
  level: "error" | "warning";
  blockId: string | null;
  message: string;
}
