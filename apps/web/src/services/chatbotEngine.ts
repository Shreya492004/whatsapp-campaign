import type { Block, BlockDataMap, BlockType, BotIssue, Chatbot, ChoiceOption } from "../types/chatbot";
import type { CustomField, Tag } from "../types/contacts";
import type { Team } from "../types/routing";
import type { Member } from "../types/team";

/**
 * Pure chatbot logic shared by the editor (ports, defaults, validation) and
 * the test chat (a step-by-step simulator). In production the same graph is
 * executed by the backend when webhook messages arrive.
 */

export const BUTTON_LIMIT = 3;
export const BUTTON_LABEL_MAX = 20;
export const LIST_LIMIT = 10;
export const LIST_LABEL_MAX = 24;
export const TEXT_MAX = 1024;
/** Stops a misconfigured loop from running forever. */
const MAX_STEPS = 40;

export interface BlockTypeInfo {
  label: string;
  description: string;
  /** Category for the palette. */
  group: "Send" | "Ask" | "Logic" | "Actions";
}

export const BLOCK_TYPES: Record<Exclude<BlockType, "start">, BlockTypeInfo> = {
  message: { label: "Send message", description: "Text the customer", group: "Send" },
  buttons: { label: "Reply buttons", description: "Up to 3 quick choices", group: "Ask" },
  list: { label: "List menu", description: "Up to 10 options", group: "Ask" },
  question: { label: "Ask a question", description: "Save the answer to a field", group: "Ask" },
  condition: { label: "Condition", description: "Branch on a tag or field", group: "Logic" },
  wait: { label: "Wait", description: "Pause before continuing", group: "Logic" },
  tag: { label: "Add / remove tag", description: "Label the contact", group: "Actions" },
  set_field: { label: "Update field", description: "Set a contact field", group: "Actions" },
  assign: { label: "Hand off to team", description: "Assign and stop the bot", group: "Actions" },
  end: { label: "End", description: "Finish the conversation", group: "Actions" },
};

const optionId = () => `o-${crypto.randomUUID().slice(0, 6)}`;

export function defaultData<K extends BlockType>(type: K): BlockDataMap[K] {
  const defaults: { [T in BlockType]: BlockDataMap[T] } = {
    start: {},
    message: { text: "" },
    question: { text: "", saveTo: "name", validation: "text", retryText: "" },
    buttons: { text: "", options: [{ id: optionId(), label: "Yes" }, { id: optionId(), label: "No" }] },
    list: { text: "", buttonLabel: "View options", options: [{ id: optionId(), label: "Option 1" }] },
    condition: { subject: "field", tagId: "", fieldKey: "", operator: "equals", value: "" },
    tag: { action: "add", tagId: "" },
    set_field: { fieldKey: "", value: "" },
    assign: { target: "team", memberId: "", teamId: "", note: "" },
    wait: { minutes: 30 },
    end: { text: "" },
  };
  return structuredClone(defaults[type]);
}

export function newOption(label: string): ChoiceOption {
  return { id: optionId(), label };
}

/** Output ports of a block, in display order. */
export function outputsOf(block: Block): { port: string; label: string }[] {
  switch (block.type) {
    case "buttons":
    case "list":
      return block.data.options.map((o) => ({ port: o.id, label: o.label || "(no label)" }));
    case "condition":
      return [
        { port: "yes", label: "Yes" },
        { port: "no", label: "No" },
      ];
    case "assign":
    case "end":
      return [];
    case "question":
      return [{ port: "next", label: "After answer" }];
    default:
      return [{ port: "next", label: "Then" }];
  }
}

/** Fields a question can save into. */
export function saveTargets(fields: CustomField[]): { value: string; label: string }[] {
  return [{ value: "name", label: "Name" }, { value: "email", label: "Email" }, ...fields.map((f) => ({ value: f.key, label: f.label }))];
}

export interface BotContext {
  fields: CustomField[];
  tags: Tag[];
  teams: Team[];
  members: Member[];
}

/** Errors block turning the bot on; warnings are shown but allowed. */
export function validateBot(bot: Pick<Chatbot, "name" | "trigger" | "blocks" | "connections">, ctx: BotContext): BotIssue[] {
  const issues: BotIssue[] = [];
  const err = (blockId: string | null, message: string) => issues.push({ level: "error", blockId, message });
  const warn = (blockId: string | null, message: string) => issues.push({ level: "warning", blockId, message });
  if (!bot.name.trim()) err(null, "Give the chatbot a name.");
  if (bot.trigger.kind === "keyword" && bot.trigger.keywords.length === 0) err(null, "Add at least one trigger keyword, or start it only from rules.");

  const start = bot.blocks.find((b) => b.type === "start");
  if (!start) err(null, "The chatbot has no start block.");
  const fieldKeys = new Set(saveTargets(ctx.fields).map((f) => f.value));

  for (const b of bot.blocks) {
    const name = b.type === "start" ? "Start" : BLOCK_TYPES[b.type].label;
    switch (b.type) {
      case "message":
        if (!b.data.text.trim()) err(b.id, `${name}: write the message.`);
        break;
      case "question":
        if (!b.data.text.trim()) err(b.id, `${name}: write the question.`);
        if (!fieldKeys.has(b.data.saveTo)) err(b.id, `${name}: choose where to save the answer.`);
        break;
      case "buttons":
      case "list": {
        const limit = b.type === "buttons" ? BUTTON_LIMIT : LIST_LIMIT;
        const max = b.type === "buttons" ? BUTTON_LABEL_MAX : LIST_LABEL_MAX;
        if (!b.data.text.trim()) err(b.id, `${name}: write the message shown with the options.`);
        if (b.data.options.length === 0) err(b.id, `${name}: add at least one option.`);
        if (b.data.options.length > limit) err(b.id, `${name}: WhatsApp allows at most ${limit} options.`);
        const labels = b.data.options.map((o) => o.label.trim().toLowerCase());
        if (labels.some((l) => !l)) err(b.id, `${name}: every option needs a label.`);
        if (b.data.options.some((o) => o.label.length > max)) err(b.id, `${name}: option labels can be at most ${max} characters.`);
        if (new Set(labels).size !== labels.length) err(b.id, `${name}: option labels must be different.`);
        if (b.type === "list" && !b.data.buttonLabel.trim()) err(b.id, `${name}: add the menu button label.`);
        break;
      }
      case "condition":
        if (b.data.subject === "tag" && !ctx.tags.some((t) => t.id === b.data.tagId)) err(b.id, `${name}: choose a tag.`);
        if (b.data.subject === "field" && !fieldKeys.has(b.data.fieldKey)) err(b.id, `${name}: choose a field.`);
        if (b.data.subject === "field" && b.data.operator !== "is_set" && !b.data.value.trim()) err(b.id, `${name}: enter the value to compare.`);
        break;
      case "tag":
        if (!ctx.tags.some((t) => t.id === b.data.tagId)) err(b.id, `${name}: choose a tag.`);
        break;
      case "set_field":
        if (!fieldKeys.has(b.data.fieldKey)) err(b.id, `${name}: choose a field.`);
        break;
      case "assign":
        if (b.data.target === "team" && !ctx.teams.some((t) => t.id === b.data.teamId)) err(b.id, `${name}: choose a team.`);
        if (b.data.target === "agent" && !ctx.members.some((m) => m.id === b.data.memberId && m.status === "active")) err(b.id, `${name}: choose an active agent.`);
        break;
      case "wait":
        if (!Number.isInteger(b.data.minutes) || b.data.minutes < 1 || b.data.minutes > 1380) err(b.id, `${name}: wait 1 minute to 23 hours (the reply window is 24 hours).`);
        break;
    }
    for (const out of outputsOf(b)) {
      if (!bot.connections.some((c) => c.from === b.id && c.port === out.port)) {
        warn(b.id, `${name}: "${out.label}" isn't connected, so the bot stops there.`);
      }
    }
  }

  // Blocks the start can't reach never run.
  if (start) {
    const seen = new Set([start.id]);
    const queue = [start.id];
    while (queue.length) {
      const id = queue.shift()!;
      for (const c of bot.connections) if (c.from === id && !seen.has(c.to)) (seen.add(c.to), queue.push(c.to));
    }
    for (const b of bot.blocks) if (!seen.has(b.id)) warn(b.id, `${b.type === "start" ? "Start" : BLOCK_TYPES[b.type].label}: no path leads here, so it never runs.`);
  }
  return issues;
}

/* ---------- Simulator ---------- */

export interface SimContact {
  name: string;
  email: string;
  tagIds: string[];
  fields: Record<string, string>;
}

export interface SimLine {
  from: "bot" | "user" | "system";
  text: string;
  /** Choices shown with a buttons or list message. */
  options?: ChoiceOption[];
  listButton?: string;
  blockId?: string;
}

export interface SimState {
  /** Block waiting for the customer's input, or null when finished. */
  waitingAt: string | null;
  done: boolean;
  contact: SimContact;
  lines: SimLine[];
  /** Blocks visited, for highlighting the path in the editor. */
  path: string[];
}

/** Fills {first_name}, {name}, {email} and {field_key} placeholders. */
export function fillText(text: string, contact: SimContact): string {
  const first = contact.name.trim().split(/\s+/)[0] || "there";
  return text.replace(/\{([a-z0-9_]+)\}/gi, (whole, key: string) => {
    if (key === "first_name") return first;
    if (key === "name") return contact.name || "there";
    if (key === "email") return contact.email || whole;
    return contact.fields[key] ?? whole;
  });
}

function readField(contact: SimContact, key: string): string {
  if (key === "name") return contact.name;
  if (key === "email") return contact.email;
  return contact.fields[key] ?? "";
}

function writeField(contact: SimContact, key: string, value: string): SimContact {
  if (key === "name") return { ...contact, name: value };
  if (key === "email") return { ...contact, email: value };
  return { ...contact, fields: { ...contact.fields, [key]: value } };
}

export function checkAnswer(value: string, validation: string): boolean {
  const v = value.trim();
  if (!v) return false;
  switch (validation) {
    case "number":
      return /^-?\d+(\.\d+)?$/.test(v.replace(/,/g, ""));
    case "email":
      return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v);
    case "date":
      return !Number.isNaN(Date.parse(v)) || /^\d{1,2}[/-]\d{1,2}[/-]\d{2,4}$/.test(v);
    default:
      return true;
  }
}

function next(bot: Chatbot, blockId: string, port: string): Block | null {
  const c = bot.connections.find((x) => x.from === blockId && x.port === port);
  return c ? (bot.blocks.find((b) => b.id === c.to) ?? null) : null;
}

/** Runs blocks from `block` until one needs customer input or the bot ends. */
function runFrom(bot: Chatbot, block: Block | null, state: SimState, ctx: BotContext): SimState {
  let s = { ...state, lines: [...state.lines], path: [...state.path] };
  let current = block;
  let steps = 0;
  while (current) {
    if (++steps > MAX_STEPS) {
      s.lines.push({ from: "system", text: "Stopped: the bot looped more than 40 steps. Check for a cycle without a question." });
      return { ...s, waitingAt: null, done: true };
    }
    s.path.push(current.id);
    const b: Block = current;
    switch (b.type) {
      case "start":
        current = next(bot, b.id, "next");
        break;
      case "message":
        s.lines.push({ from: "bot", text: fillText(b.data.text, s.contact), blockId: b.id });
        current = next(bot, b.id, "next");
        break;
      case "question":
        s.lines.push({ from: "bot", text: fillText(b.data.text, s.contact), blockId: b.id });
        return { ...s, waitingAt: b.id, done: false };
      case "buttons":
        s.lines.push({ from: "bot", text: fillText(b.data.text, s.contact), options: b.data.options, blockId: b.id });
        return { ...s, waitingAt: b.id, done: false };
      case "list":
        s.lines.push({ from: "bot", text: fillText(b.data.text, s.contact), options: b.data.options, listButton: b.data.buttonLabel, blockId: b.id });
        return { ...s, waitingAt: b.id, done: false };
      case "condition": {
        let pass: boolean;
        if (b.data.subject === "tag") pass = s.contact.tagIds.includes(b.data.tagId);
        else {
          const value = readField(s.contact, b.data.fieldKey).trim().toLowerCase();
          const want = b.data.value.trim().toLowerCase();
          pass = b.data.operator === "is_set" ? value !== "" : b.data.operator === "contains" ? value.includes(want) : value === want;
        }
        const label = b.data.subject === "tag" ? `tag "${ctx.tags.find((t) => t.id === b.data.tagId)?.name ?? "?"}"` : `${b.data.fieldKey} ${b.data.operator.replace("_", " ")} ${b.data.operator === "is_set" ? "" : `"${b.data.value}"`}`;
        s.lines.push({ from: "system", text: `Condition ${label.trim()} → ${pass ? "Yes" : "No"}`, blockId: b.id });
        current = next(bot, b.id, pass ? "yes" : "no");
        break;
      }
      case "tag": {
        const has = s.contact.tagIds.includes(b.data.tagId);
        const tagIds = b.data.action === "add" ? (has ? s.contact.tagIds : [...s.contact.tagIds, b.data.tagId]) : s.contact.tagIds.filter((t) => t !== b.data.tagId);
        s.contact = { ...s.contact, tagIds };
        s.lines.push({ from: "system", text: `${b.data.action === "add" ? "Added" : "Removed"} tag "${ctx.tags.find((t) => t.id === b.data.tagId)?.name ?? "?"}"`, blockId: b.id });
        current = next(bot, b.id, "next");
        break;
      }
      case "set_field": {
        const value = fillText(b.data.value, s.contact);
        s.contact = writeField(s.contact, b.data.fieldKey, value);
        s.lines.push({ from: "system", text: `Set ${b.data.fieldKey} = "${value}"`, blockId: b.id });
        current = next(bot, b.id, "next");
        break;
      }
      case "wait":
        s.lines.push({ from: "system", text: `Waits ${b.data.minutes} min (skipped in the test chat)`, blockId: b.id });
        current = next(bot, b.id, "next");
        break;
      case "assign": {
        const who =
          b.data.target === "team"
            ? `team ${ctx.teams.find((t) => t.id === b.data.teamId)?.name ?? "?"}`
            : (ctx.members.find((m) => m.id === b.data.memberId)?.name ?? "an agent");
        s.lines.push({ from: "system", text: `Handed off to ${who}. The bot stops and an agent continues.`, blockId: b.id });
        return { ...s, waitingAt: null, done: true };
      }
      case "end":
        if (b.data.text.trim()) s.lines.push({ from: "bot", text: fillText(b.data.text, s.contact), blockId: b.id });
        s.lines.push({ from: "system", text: "Conversation ended.", blockId: b.id });
        return { ...s, waitingAt: null, done: true };
    }
  }
  s.lines.push({ from: "system", text: "The bot stopped: the last block has no next step connected." });
  return { ...s, waitingAt: null, done: true };
}

export function startSim(bot: Chatbot, contact: SimContact, ctx: BotContext): SimState {
  const start = bot.blocks.find((b) => b.type === "start") ?? null;
  return runFrom(bot, start, { waitingAt: null, done: false, contact, lines: [], path: [] }, ctx);
}

/** Feeds a typed message or a tapped option into the block that is waiting. */
export function answerSim(bot: Chatbot, state: SimState, input: { text: string; optionId?: string }, ctx: BotContext): SimState {
  const block = bot.blocks.find((b) => b.id === state.waitingAt);
  if (!block || state.done) return state;
  const s: SimState = { ...state, lines: [...state.lines, { from: "user", text: input.text }] };
  if (block.type === "question") {
    if (!checkAnswer(input.text, block.data.validation)) {
      const retry = block.data.retryText.trim() || `Please send a valid ${block.data.validation === "text" ? "answer" : block.data.validation}.`;
      return { ...s, lines: [...s.lines, { from: "bot", text: retry, blockId: block.id }] };
    }
    const saved: SimState = { ...s, contact: writeField(s.contact, block.data.saveTo, input.text.trim()) };
    saved.lines.push({ from: "system", text: `Saved "${input.text.trim()}" to ${block.data.saveTo}` });
    return runFrom(bot, next(bot, block.id, "next"), saved, ctx);
  }
  if (block.type === "buttons" || block.type === "list") {
    // A tap sends the option id; typed text matching a label also counts, as on WhatsApp.
    const option = block.data.options.find((o) => o.id === input.optionId) ?? block.data.options.find((o) => o.label.trim().toLowerCase() === input.text.trim().toLowerCase());
    if (!option) {
      return { ...s, lines: [...s.lines, { from: "bot", text: "Please choose one of the options.", options: block.data.options, listButton: block.type === "list" ? block.data.buttonLabel : undefined, blockId: block.id }] };
    }
    return runFrom(bot, next(bot, block.id, option.id), s, ctx);
  }
  return s;
}
