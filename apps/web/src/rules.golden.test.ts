/**
 * Golden fixtures shared with the Rust API (apps/api/src/rules/golden.rs).
 * Both suites load shared/fixtures/*.json, so a rule that changes on one side
 * fails the other side's tests until both agree.
 */
import { describe, expect, it } from "vitest";
import audienceFixtures from "../../../shared/fixtures/audience.json";
import segmentFixtures from "../../../shared/fixtures/segments.json";
import templateFixtures from "../../../shared/fixtures/templates.json";
import inboxFixtures from "../../../shared/fixtures/inbox.json";
import automationFixtures from "../../../shared/fixtures/automation.json";
import chatbotFixtures from "../../../shared/fixtures/chatbot.json";
import sequenceFixtures from "../../../shared/fixtures/sequences.json";
import { advance, describeDelay, holdShiftMs, stepOffsetMs } from "./services/sequenceRules";
import type { DelayUnit } from "./types/sequences";
import { decideRoute, keywordMatches, type RouteContact } from "./services/automationRules";
import { answerSim, checkAnswer, fillText, startSim, validateBot, type BotContext, type SimContact } from "./services/chatbotEngine";
import type { KeywordMatch } from "./types/automation";
import type { Chatbot } from "./types/chatbot";
import type { RoutingRule, RoutingSettings } from "./types/routing";
import { fillReply, isOverdueBy, isWindowOpen, mentionsIn, waitingSinceIn, type WaitingMessage } from "./services/inboxRules";
import { cleanTemplateInput, placeholdersIn, validateTemplate } from "./services/templateRules";
import type { TemplateInput } from "./types/templates";
import { fillPlaceholders, resolveAudience, resolveSource, summarizeEligibility } from "./services/audience";
import { matchesCondition, matchesGroups, validateGroups } from "./services/segmentRules";
import type { CampaignAudience } from "./types/campaigns";
import type { Contact, CustomField, Segment, SegmentCondition, Tag } from "./types/contacts";
import { parseCsv, toCsv } from "./utils/csv";
import { isValidEmail } from "./utils/format";
import { isValidPhone, maskPhone, normalizePhone } from "./utils/phone";

type FixtureContact = Pick<Contact, "name" | "phone" | "email" | "tagIds" | "fields" | "consent">;

const people = segmentFixtures.contacts as Record<string, FixtureContact>;
const contact = (name: string): Contact => ({
  id: name,
  consentSource: null,
  consentAt: null,
  optedOutAt: null,
  createdAt: "",
  updatedAt: "",
  lastMessageAt: null,
  ...people[name],
});

describe("segment rules", () => {
  it.each(segmentFixtures.conditions.map((c, i) => [i, c] as const))("condition case %i", (_, c) => {
    expect(matchesCondition(contact(c.contact), c.condition as SegmentCondition)).toBe(c.expected);
  });

  it.each(segmentFixtures.groups.map((c, i) => [i, c] as const))("group case %i", (_, c) => {
    expect(matchesGroups(contact(c.contact), c.groups as SegmentCondition[][])).toBe(c.expected);
  });

  it.each(segmentFixtures.validate.cases.map((c, i) => [i, c] as const))("validate case %i", (_, c) => {
    const run = () => validateGroups(c.groups as SegmentCondition[][], segmentFixtures.validate.fields as CustomField[], segmentFixtures.validate.tags as Tag[]);
    if (c.error === null) expect(run).not.toThrow();
    else expect(run).toThrow(c.error);
  });
});

describe("audience and text", () => {
  it("resolveSource", () => {
    for (const c of audienceFixtures.resolveSource) expect(resolveSource(contact(c.contact), c.source, c.fallback)).toBe(c.expected);
  });

  it("fillPlaceholders", () => {
    for (const c of audienceFixtures.fillPlaceholders) {
      const values = Object.fromEntries(Object.entries(c.values).map(([k, v]) => [Number(k), v]));
      expect(fillPlaceholders(c.text, values)).toBe(c.expected);
    }
  });

  it("summarizeEligibility", () => {
    const s = audienceFixtures.summarize;
    expect(summarizeEligibility(s.contacts.map(contact))).toEqual(s.expected);
  });

  it("resolveAudience", () => {
    const r = audienceFixtures.resolveAudience;
    const list = r.contacts.map(contact);
    const segments = r.segments.map((s) => ({ ...s, name: s.id, description: "", createdAt: "" })) as Segment[];
    for (const c of r.cases) {
      expect(resolveAudience(c.audience as CampaignAudience, list, segments).map((x) => x.id)).toEqual(c.expected);
    }
  });
});

describe("phones, emails and CSV", () => {
  it("maskPhone", () => {
    for (const c of audienceFixtures.maskPhone) expect(maskPhone(c.phone)).toBe(c.expected);
  });
  it("normalizePhone / isValidPhone / isValidEmail", () => {
    for (const c of audienceFixtures.normalizePhone) expect(normalizePhone(c.phone)).toBe(c.expected);
    for (const c of audienceFixtures.isValidPhone) expect(isValidPhone(c.phone)).toBe(c.expected);
    for (const c of audienceFixtures.isValidEmail) expect(isValidEmail(c.email)).toBe(c.expected);
  });
  it("parseCsv / toCsv", () => {
    for (const c of audienceFixtures.parseCsv) expect(parseCsv(c.text)).toEqual(c.expected);
    for (const c of audienceFixtures.toCsv) expect(toCsv(c.header, c.rows)).toBe(c.expected);
  });
});

describe("template rules", () => {
  const input = (patch: object) => ({ ...templateFixtures.base, ...patch }) as TemplateInput;

  it("placeholdersIn", () => {
    for (const c of templateFixtures.placeholders) expect(placeholdersIn(c.text)).toEqual(c.expected);
  });

  it.each(templateFixtures.validate.map((c) => [c.name, c] as const))("validate: %s", (_, c) => {
    expect(validateTemplate(input(c.input))).toEqual(c.errors);
  });

  it.each(templateFixtures.clean.map((c) => [c.name, c] as const))("clean: %s", (_, c) => {
    const cleaned = cleanTemplateInput(input(c.input)) as unknown as Record<string, unknown>;
    for (const [key, value] of Object.entries(c.expected)) expect(cleaned[key]).toEqual(value);
  });
});

describe("inbox rules", () => {
  const t = Date.parse(inboxFixtures.now);
  it("mentionsIn", () => {
    for (const c of inboxFixtures.mentions) expect(mentionsIn(c.text, inboxFixtures.members)).toEqual(c.expected);
  });
  it("isWindowOpen", () => {
    for (const c of inboxFixtures.window) expect(isWindowOpen(c.lastCustomerMessageAt, t)).toBe(c.expected);
  });
  it("waitingSinceIn", () => {
    for (const c of inboxFixtures.waiting) expect(waitingSinceIn(c.status, c.blocked, c.messages as WaitingMessage[])).toBe(c.expected);
  });
  it("isOverdueBy", () => {
    for (const c of inboxFixtures.overdue) expect(isOverdueBy(c.since, c.target, t)).toBe(c.expected);
  });
  it("fillReply", () => {
    for (const c of inboxFixtures.fillReply) expect(fillReply(c.text, c.name === null ? null : { name: c.name })).toBe(c.expected);
  });
});

describe("automation rules", () => {
  it("keywordMatches", () => {
    for (const c of automationFixtures.keywords) expect(keywordMatches(c.message, c.keyword, c.match as KeywordMatch), JSON.stringify(c)).toBe(c.expected);
  });
  it.each(automationFixtures.routing.cases.map((c) => [c.name, c] as const))("route: %s", (_, c) => {
    const r = automationFixtures.routing;
    const { decision, teamId } = decideRoute({
      rules: r.rules as RoutingRule[],
      settings: c.settings as RoutingSettings,
      teams: r.teams,
      members: r.members,
      contact: c.contact as RouteContact,
      message: c.message,
    });
    expect({ memberId: decision.memberId, ruleId: decision.ruleId, teamId, reason: decision.reason }).toEqual(c.expected);
  });
});

describe("chatbot engine", () => {
  const ctx = chatbotFixtures.ctx as unknown as BotContext;
  const bot = chatbotFixtures.bot as unknown as Chatbot;
  it.each(chatbotFixtures.runs.map((r) => [r.name, r] as const))("run: %s", (_, run) => {
    let state = startSim(bot, run.contact as SimContact, ctx);
    for (const a of run.answers) state = answerSim(bot, state, a, ctx);
    expect(state.lines.map((l) => [l.from, l.text])).toEqual(run.expected.lines);
    expect(state.waitingAt).toBe(run.expected.waitingAt);
    expect(state.done).toBe(run.expected.done);
    expect(state.contact).toEqual(run.expected.contact);
  });
  it("checkAnswer / fillText", () => {
    for (const c of chatbotFixtures.checkAnswer) expect(checkAnswer(c.value, c.validation), c.value).toBe(c.expected);
    for (const c of chatbotFixtures.fillText) expect(fillText(c.text, c.contact as SimContact)).toBe(c.expected);
  });
  it("validateBot", () => {
    const issues = validateBot(chatbotFixtures.validate.bot as unknown as Chatbot, ctx);
    expect(issues.map((i) => [i.level, i.blockId, i.message])).toEqual(chatbotFixtures.validate.expected);
  });
});

describe("sequence rules", () => {
  const steps = sequenceFixtures.steps as { delay: number; unit: DelayUnit }[];
  it("offsets and descriptions", () => {
    steps.forEach((s, i) => {
      expect(stepOffsetMs(steps, i)).toBe(sequenceFixtures.offsets[i]);
      expect(describeDelay(s, i)).toBe(sequenceFixtures.describe[i]);
    });
    for (const c of sequenceFixtures.describeExtra) expect(describeDelay(c.step as { delay: number; unit: DelayUnit }, c.index)).toBe(c.expected);
  });
  it.each(sequenceFixtures.advance.map((c) => [c.name, c] as const))("advance: %s", (_, c) => {
    expect(advance(c.e, steps, Date.parse(c.now), c.replyAt ? Date.parse(c.replyAt) : null)).toEqual(c.expected);
  });
  it("holdShiftMs", () => {
    for (const c of sequenceFixtures.hold) expect(holdShiftMs(c.e, steps, Date.parse(c.at))).toBe(c.expected);
  });
});
