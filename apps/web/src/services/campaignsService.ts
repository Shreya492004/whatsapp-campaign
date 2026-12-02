import type { Campaign, CampaignDraft, CampaignRecipient, EligibilitySummary } from "../types/campaigns";
import type { Contact } from "../types/contacts";
import type { Actor } from "../types/team";
import type { QualityRating } from "../types/whatsapp";
import { api } from "./apiClient";
import { fillPlaceholders, isEligible, resolveAudience, resolveSource, summarizeEligibility } from "./audience";
import { audienceData } from "./audienceCache";

/**
 * /api/v1/campaigns. Sending runs on the server: recipient rows, a paced job
 * per WhatsApp number, idempotent launch, and statuses from Meta webhooks.
 * "Accepted by the API" is never treated as delivered.
 */

export function previewMessage(contact: Contact, templateBody: string, variableMap: Record<number, string>): string {
  const values: Record<number, string> = {};
  for (const [index, source] of Object.entries(variableMap)) values[Number(index)] = resolveSource(contact, source, "—");
  return fillPlaceholders(templateBody, values);
}

export interface CampaignOverview {
  /** True when nothing was sent in the period, so the page offers sample data. */
  empty: boolean;
  funnel: { sent: number; delivered: number; read: number; replied: number; failed: number; queued: number; sending: number };
  limit: { used: number; cap: number | null; label: string; accountName: string } | null;
  quality: QualityRating | null;
  consecutiveDays: number;
}

/** "1K business-initiated / 24h" → 1000; "Unlimited" → null. */
export function parseMessagingLimit(label: string): number | null {
  const m = /([\d.]+)\s*([KkMm]?)/.exec(label);
  if (!m || /unlimited/i.test(label)) return null;
  const n = Number(m[1]) * (m[2].toLowerCase() === "k" ? 1_000 : m[2].toLowerCase() === "m" ? 1_000_000 : 1);
  return Number.isFinite(n) ? n : null;
}

/** The last campaign list from the API, for the planner calendar. */
let listCache: Campaign[] | null = null;

function audienceSource() {
  return audienceData() ?? { contacts: [], segments: [] };
}

const enc = encodeURIComponent;

export const campaignsService = {
  /** Summary tiles for the Campaigns page: funnel for the period, Meta limit and quality. */
  async overview(_actor: Actor, days = 7): Promise<CampaignOverview> {
    return api.get<CampaignOverview>(`/campaigns/overview?days=${days}`);
  },

  /** Campaigns placed on the planner calendar: scheduled ones by send time, others by start time. */
  plannerItems(): { id: string; name: string; status: Campaign["status"]; at: string }[] {
    return (listCache ?? [])
      .filter((c) => c.status !== "draft")
      .map((c) => ({ id: c.id, name: c.name, status: c.status, at: (c.status === "scheduled" ? c.scheduledAt : c.startedAt) ?? c.createdAt }))
      .sort((a, b) => a.at.localeCompare(b.at));
  },

  async list(_actor: Actor): Promise<Campaign[]> {
    listCache = await api.get<Campaign[]>("/campaigns");
    return structuredClone(listCache);
  },

  async get(_actor: Actor, id: string): Promise<{ campaign: Campaign; recipients: CampaignRecipient[] }> {
    return api.get(`/campaigns/${enc(id)}`);
  },

  /** Counted on the contacts last loaded from the API; the server re-checks at launch. */
  eligibility(audience: CampaignDraft["audience"]): EligibilitySummary {
    const { contacts, segments } = audienceSource();
    return summarizeEligibility(resolveAudience(audience, contacts, segments));
  },

  sampleRecipients(audience: CampaignDraft["audience"], count = 3): Contact[] {
    const { contacts, segments } = audienceSource();
    return structuredClone(resolveAudience(audience, contacts, segments).filter(isEligible).slice(0, count));
  },

  async saveDraft(_actor: Actor, draft: CampaignDraft, id?: string): Promise<Campaign> {
    return id ? api.put<Campaign>(`/campaigns/${enc(id)}`, draft) : api.post<Campaign>("/campaigns", draft);
  },

  /**
   * Sends now or schedules. `idempotencyKey` is generated once per wizard
   * session so a double-click or retry can't send the campaign twice: the
   * server returns the first result instead.
   */
  async launch(_actor: Actor, draft: CampaignDraft, options: { scheduledAt: string | null; idempotencyKey: string }, id?: string): Promise<Campaign> {
    return api.post<Campaign>("/campaigns/launch", { draft, scheduledAt: options.scheduledAt, id: id ?? null }, { idempotencyKey: options.idempotencyKey });
  },

  async sendTest(_actor: Actor, draft: CampaignDraft, phone: string): Promise<void> {
    await api.post("/campaigns/test", { draft, phone });
  },

  async setStatus(_actor: Actor, id: string, action: "pause" | "resume" | "cancel"): Promise<void> {
    await api.post(`/campaigns/${enc(id)}/status`, { action });
  },

  async remove(_actor: Actor, id: string): Promise<void> {
    await api.delete(`/campaigns/${enc(id)}`);
  },
};
