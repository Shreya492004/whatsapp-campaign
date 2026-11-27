import { hasPermission } from "../config/permissions";
import type { Actor } from "../types/team";
import { DAY } from "../utils/time";
import { inboxService } from "./inboxService";
import { delay, requirePermission } from "./serviceUtils";
import { db } from "./store";

/** Stand-in for /api/v1/analytics. Aggregates recorded recipient and webhook events only. */

export interface AnalyticsFilters {
  days: 7 | 30 | 90;
  accountId: string;
  campaignId: string;
}

export interface DailyPoint {
  date: string;
  sent: number;
  delivered: number;
  read: number;
  failed: number;
}

export interface CampaignRow {
  id: string;
  name: string;
  status: string;
  startedAt: string | null;
  recipients: number;
  delivered: number;
  read: number;
  failed: number;
  excluded: number;
}

export interface AnalyticsReport {
  totals: { sent: number; delivered: number; read: number; failed: number };
  daily: DailyPoint[];
  campaigns: CampaignRow[];
  contactGrowth: { date: string; added: number; optedOut: number }[];
  newContacts: number;
  optOuts: number;
  agents: ReturnType<typeof inboxService.workload> | null;
}

const dayKey = (iso: string) => iso.slice(0, 10);

export const analyticsService = {
  async report(actor: Actor, filters: AnalyticsFilters): Promise<AnalyticsReport> {
    await delay(300);
    requirePermission(actor, "analytics:view");
    const since = Date.now() - filters.days * DAY;
    const campaigns = db.campaigns.filter(
      (c) =>
        (filters.accountId === "all" || c.accountId === filters.accountId) &&
        (filters.campaignId === "all" || c.id === filters.campaignId),
    );
    const ids = new Set(campaigns.map((c) => c.id));
    const recipients = db.recipients.filter((r) => ids.has(r.campaignId) && new Date(r.updatedAt).getTime() >= since);

    const days: DailyPoint[] = Array.from({ length: filters.days }, (_, i) => ({
      date: dayKey(new Date(Date.now() - (filters.days - 1 - i) * DAY).toISOString()),
      sent: 0,
      delivered: 0,
      read: 0,
      failed: 0,
    }));
    const byDay = new Map(days.map((d) => [d.date, d]));
    for (const r of recipients) {
      const d = byDay.get(dayKey(r.updatedAt));
      if (!d) continue;
      if (r.status === "failed") d.failed++;
      if (r.status === "sent" || r.status === "delivered" || r.status === "read") d.sent++;
      if (r.status === "delivered" || r.status === "read") d.delivered++;
      if (r.status === "read") d.read++;
    }
    const totals = days.reduce(
      (t, d) => ({ sent: t.sent + d.sent, delivered: t.delivered + d.delivered, read: t.read + d.read, failed: t.failed + d.failed }),
      { sent: 0, delivered: 0, read: 0, failed: 0 },
    );

    const weeks = Math.ceil(filters.days / 7);
    const contactGrowth = Array.from({ length: weeks }, (_, i) => {
      const end = Date.now() - (weeks - 1 - i) * 7 * DAY;
      const start = end - 7 * DAY;
      const inRange = (iso: string | null) => !!iso && new Date(iso).getTime() > start && new Date(iso).getTime() <= end;
      return {
        date: dayKey(new Date(end).toISOString()),
        added: db.contacts.filter((c) => inRange(c.createdAt)).length,
        optedOut: db.contacts.filter((c) => inRange(c.optedOutAt)).length,
      };
    });

    return {
      totals,
      daily: days,
      campaigns: campaigns
        .filter((c) => c.startedAt && new Date(c.startedAt).getTime() >= since)
        .map((c) => ({
          id: c.id,
          name: c.name,
          status: c.status,
          startedAt: c.startedAt,
          recipients: c.stats.total,
          delivered: c.stats.delivered,
          read: c.stats.read,
          failed: c.stats.failed,
          excluded: c.stats.excluded,
        })),
      contactGrowth,
      newContacts: contactGrowth.reduce((s, w) => s + w.added, 0),
      optOuts: contactGrowth.reduce((s, w) => s + w.optedOut, 0),
      agents: hasPermission(actor.role, "team:view") ? inboxService.workload() : null,
    };
  },
};
