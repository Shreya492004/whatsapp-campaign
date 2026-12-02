import type { Block, BlockType } from "../../types/chatbot";
import type { CustomField, Tag } from "../../types/contacts";
import type { Team } from "../../types/routing";
import type { Member } from "../../types/team";
import { outputsOf } from "../../services/chatbotEngine";

/** Fixed node geometry so connection end points can be computed without measuring the DOM. */
export const NODE_W = 240;
export const NODE_HEAD = 36;
export const NODE_BODY = 58;
export const NODE_ROW = 30;
export const NODE_PAD = 8;

export function nodeHeight(block: Block): number {
  return NODE_HEAD + NODE_BODY + outputsOf(block).length * NODE_ROW + NODE_PAD;
}

/** Where a connection leaves a block (right edge, centre of the output row). */
export function portPoint(block: Block, port: string): { x: number; y: number } | null {
  const index = outputsOf(block).findIndex((o) => o.port === port);
  if (index < 0) return null;
  return { x: block.x + NODE_W, y: block.y + NODE_HEAD + NODE_BODY + index * NODE_ROW + NODE_ROW / 2 };
}

/** Where a connection enters a block (left edge of the header). */
export function inputPoint(block: Block): { x: number; y: number } {
  return { x: block.x, y: block.y + NODE_HEAD / 2 };
}

export function curve(a: { x: number; y: number }, b: { x: number; y: number }): string {
  const dx = Math.max(60, Math.abs(b.x - a.x) / 2);
  return `M ${a.x} ${a.y} C ${a.x + dx} ${a.y}, ${b.x - dx} ${b.y}, ${b.x} ${b.y}`;
}

/** Accent colour per block family. */
export const BLOCK_TONE: Record<BlockType, string> = {
  start: "start",
  message: "send",
  buttons: "ask",
  list: "ask",
  question: "ask",
  condition: "logic",
  wait: "logic",
  tag: "action",
  set_field: "action",
  assign: "handoff",
  end: "handoff",
};

export interface SummaryContext {
  fields: CustomField[];
  tags: Tag[];
  teams: Team[];
  members: Member[];
  triggerText: string;
}

/** One- or two-line description shown in the node body. */
export function blockSummary(block: Block, ctx: SummaryContext): string {
  const fieldLabel = (key: string) => (key === "name" ? "Name" : key === "email" ? "Email" : (ctx.fields.find((f) => f.key === key)?.label ?? key));
  const tagName = (id: string) => ctx.tags.find((t) => t.id === id)?.name ?? "no tag chosen";
  switch (block.type) {
    case "start":
      return ctx.triggerText;
    case "message":
    case "buttons":
    case "list":
      return block.data.text || "No text yet";
    case "question":
      return block.data.text ? `${block.data.text} → ${fieldLabel(block.data.saveTo)}` : "No question yet";
    case "condition":
      if (block.data.subject === "tag") return `Has tag "${tagName(block.data.tagId)}"?`;
      if (!block.data.fieldKey) return "No field chosen";
      return block.data.operator === "is_set" ? `${fieldLabel(block.data.fieldKey)} is filled in?` : `${fieldLabel(block.data.fieldKey)} ${block.data.operator} "${block.data.value}"?`;
    case "tag":
      return `${block.data.action === "add" ? "Add" : "Remove"} tag "${tagName(block.data.tagId)}"`;
    case "set_field":
      return block.data.fieldKey ? `${fieldLabel(block.data.fieldKey)} = "${block.data.value}"` : "No field chosen";
    case "assign":
      return block.data.target === "team"
        ? `To team ${ctx.teams.find((t) => t.id === block.data.teamId)?.name ?? "(choose)"}`
        : `To ${ctx.members.find((m) => m.id === block.data.memberId)?.name ?? "(choose an agent)"}`;
    case "wait":
      return block.data.minutes >= 60 ? `${Math.floor(block.data.minutes / 60)} h ${block.data.minutes % 60 ? `${block.data.minutes % 60} min` : ""}` : `${block.data.minutes} minutes`;
    case "end":
      return block.data.text || "Ends without a message";
  }
}
