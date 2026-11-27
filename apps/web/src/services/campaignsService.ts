import type { Campaign, CampaignDraft, CampaignRecipient, EligibilitySummary } from "../types/campaigns";
import type { Contact } from "../types/contacts";
import type { Actor } from "../types/team";
import { fillPlaceholders, isEligible, resolveAudience, resolveSource, summarizeEligibility } from "./audience";
import { advanceRecipients, buildRecipients, computeStats, isFinished } from "./campaignEngine";
import { currentPlan, delay, newId, notify, now, recordAudit, requireActiveSubscription, requirePermission } from "./serviceUtils";
import { db } from "./store";
import { BROWSER_TIMEZONE } from "../utils/time";

/**
 * Stand-in for /api/v1/campaigns. In production, sending creates recipient
 * rows and enqueues BullMQ jobs with batching, per-account rate limits,
 * retries and idempotency; statuses then come from Meta webhooks. "Accepted
 * by the API" is never treated as delivered.
 */

/** Moves scheduled campaigns whose time has come into processing, and progresses sending ones. */
function tick() {
  const t = Date.now();
  db.campaigns = db.campaigns.map((c) => {
    if (c.status === "scheduled" && c.scheduledAt && new Date(c.scheduledAt).getTime() <= t) {
      return start(c);
    }
    return c;
  });
  db.campaigns = db.campaigns.map((c) => {
    if (c.status !== "processing") return c;
    const own = db.recipients.filter((r) => r.campaignId === c.id);
    const advanced = advanceRecipients(c, own, t);
    db.recipients = [...db.recipients.filter((r) => r.campaignId !== c.id), ...advanced];
    const stats = computeStats(advanced, c.stats.excluded);
    if (isFinished(c, t)) {
      notify(
        stats.failed ? "failed_messages" : "campaign",
        stats.failed ? "Campaign finished with failures" : "Campaign completed",
        `"${c.name}": ${stats.delivered} delivered, ${stats.failed} failed of ${stats.total}.`,
        `/app/campaigns/${c.id}`,
      );
      return { ...c, stats, status: "completed", completedAt: now() };
    }
    return { ...c, stats };
  });
}

function start(campaign: Campaign): Campaign {
  const matched = resolveAudience(campaign.audience, db.contacts, db.segments);
  const eligible = matched.filter(isEligible);
  const started: Campaign = { ...campaign, status: "processing", startedAt: now() };
  const recipients = buildRecipients(started, eligible);
  db.recipients = [...db.recipients.filter((r) => r.campaignId !== campaign.id), ...recipients];
  return { ...started, stats: computeStats(recipients, matched.length - eligible.length) };
}

function find(id: string): Campaign {
  const c = db.campaigns.find((x) => x.id === id);
  if (!c) throw new Error("Campaign not found.");
  return c;
}

function validateDraft(draft: CampaignDraft) {
  if (!draft.name.trim()) throw new Error("Give the campaign a name.");
  const account = db.accounts.find((a) => a.id === draft.accountId);
  if (!account) throw new Error("Choose a WhatsApp account.");
  const template = db.templates.find((t) => t.id === draft.templateId);
  if (!template) throw new Error("Choose a template.");
  if (template.status !== "approved") throw new Error("Only approved templates can be sent.");
  return { account, template };
}

export function previewMessage(contact: Contact, templateBody: string, variableMap: Record<number, string>): string {
  const values: Record<number, string> = {};
  for (const [index, source] of Object.entries(variableMap)) values[Number(index)] = resolveSource(contact, source, "—");
  return fillPlaceholders(templateBody, values);
}

export const campaignsService = {
  async list(actor: Actor): Promise<Campaign[]> {
    await delay();
    requirePermission(actor, "campaigns:view");
    tick();
    return structuredClone(db.campaigns);
  },

  async get(actor: Actor, id: string): Promise<{ campaign: Campaign; recipients: CampaignRecipient[] }> {
    await delay(150);
    requirePermission(actor, "campaigns:view");
    tick();
    return {
      campaign: structuredClone(find(id)),
      recipients: structuredClone(db.recipients.filter((r) => r.campaignId === id)),
    };
  },

  eligibility(audience: CampaignDraft["audience"]): EligibilitySummary {
    return summarizeEligibility(resolveAudience(audience, db.contacts, db.segments));
  },

  sampleRecipients(audience: CampaignDraft["audience"], count = 3): Contact[] {
    return structuredClone(resolveAudience(audience, db.contacts, db.segments).filter(isEligible).slice(0, count));
  },

  async saveDraft(actor: Actor, draft: CampaignDraft, id?: string): Promise<Campaign> {
    await delay();
    requirePermission(actor, "campaigns:manage");
    if (!draft.name.trim()) throw new Error("Give the campaign a name.");
    if (id) {
      const existing = find(id);
      if (existing.status !== "draft") throw new Error("Only drafts can be edited.");
      const updated = { ...existing, ...draft, name: draft.name.trim() };
      db.campaigns = db.campaigns.map((c) => (c.id === id ? updated : c));
      return structuredClone(updated);
    }
    const campaign: Campaign = {
      ...draft,
      name: draft.name.trim(),
      id: newId("cp"),
      scheduledAt: null,
      timezone: BROWSER_TIMEZONE,
      status: "draft",
      createdBy: actor.name,
      createdAt: now(),
      startedAt: null,
      completedAt: null,
      stats: { total: 0, queued: 0, sent: 0, delivered: 0, read: 0, failed: 0, excluded: 0 },
    };
    db.campaigns = [campaign, ...db.campaigns];
    return structuredClone(campaign);
  },

  /**
   * Sends now or schedules. `idempotencyKey` is generated once per wizard
   * session so a double-click or retry can't send the campaign twice.
   */
  async launch(actor: Actor, draft: CampaignDraft, options: { scheduledAt: string | null; idempotencyKey: string }, id?: string): Promise<Campaign> {
    await delay(500);
    requirePermission(actor, "campaigns:manage");
    if (db.usedIdempotencyKeys.includes(options.idempotencyKey)) throw new Error("This campaign was already submitted.");
    const { account } = validateDraft(draft);
    if (account.status !== "connected") throw new Error(`${account.displayName} isn't connected. Reconnect it before sending.`);
    requireActiveSubscription();
    if (options.scheduledAt) {
      if (!currentPlan().features.campaignScheduling) throw new Error(`Scheduling isn't included in the ${currentPlan().name} plan.`);
      if (new Date(options.scheduledAt).getTime() < Date.now() + 60_000) throw new Error("Schedule at least a minute in the future.");
    }
    if (campaignsService.eligibility(draft.audience).eligible === 0) throw new Error("No eligible recipients in this audience.");

    db.usedIdempotencyKeys = [...db.usedIdempotencyKeys, options.idempotencyKey];
    const base = await campaignsService.saveDraft(actor, draft, id);
    let campaign: Campaign = { ...base, scheduledAt: options.scheduledAt, timezone: BROWSER_TIMEZONE };
    campaign = options.scheduledAt ? { ...campaign, status: "scheduled" } : start(campaign);
    db.campaigns = db.campaigns.map((c) => (c.id === campaign.id ? campaign : c));
    recordAudit(actor, "campaigns", `${options.scheduledAt ? "scheduled" : "started sending"} campaign "${campaign.name}"`);
    return structuredClone(campaign);
  },

  async sendTest(actor: Actor, draft: CampaignDraft, phone: string): Promise<void> {
    await delay(500);
    requirePermission(actor, "campaigns:manage");
    validateDraft(draft);
    if (!/^\+[1-9]\d{7,14}$/.test(phone.replace(/[\s-]/g, ""))) throw new Error("Enter the test number with country code.");
    recordAudit(actor, "campaigns", `sent a test of "${draft.name}" to ${phone}`);
  },

  async setStatus(actor: Actor, id: string, action: "pause" | "resume" | "cancel"): Promise<void> {
    await delay();
    requirePermission(actor, "campaigns:manage");
    const c = find(id);
    let status = c.status;
    if (action === "cancel" && (c.status === "scheduled" || c.status === "paused" || c.status === "processing")) status = "cancelled";
    else if (action === "pause" && c.status === "processing") status = "paused";
    else if (action === "resume" && c.status === "paused") {
      requireActiveSubscription();
      status = "processing";
    } else throw new Error(`Can't ${action} a ${c.status} campaign.`);
    // Pausing freezes the simulated progress by shifting startedAt on resume.
    let startedAt = c.startedAt;
    if (action === "pause") db.pausedAt = { ...db.pausedAt, [id]: Date.now() };
    if (action === "resume" && startedAt) {
      const pausedFor = Date.now() - (db.pausedAt[id] ?? Date.now());
      startedAt = new Date(new Date(startedAt).getTime() + pausedFor).toISOString();
    }
    if (status === "cancelled") db.recipients = db.recipients.filter((r) => !(r.campaignId === id && r.status === "queued"));
    db.campaigns = db.campaigns.map((x) =>
      x.id === id
        ? { ...x, status, startedAt, stats: status === "cancelled" ? computeStats(db.recipients.filter((r) => r.campaignId === id), x.stats.excluded) : x.stats }
        : x,
    );
    recordAudit(actor, "campaigns", `${action === "cancel" ? "cancelled" : action === "pause" ? "paused" : "resumed"} campaign "${c.name}"`);
  },

  async remove(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "campaigns:manage");
    if (find(id).status !== "draft") throw new Error("Only drafts can be deleted. Cancel the campaign instead.");
    db.campaigns = db.campaigns.filter((c) => c.id !== id);
  },
};
