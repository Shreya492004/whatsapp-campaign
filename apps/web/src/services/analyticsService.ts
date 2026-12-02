import type { Actor } from "../types/team";
import { api } from "./apiClient";
import type { inboxService } from "./inboxService";

/** /api/v1/analytics. Aggregates recorded recipient and webhook events only. */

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
  agents: Awaited<ReturnType<typeof inboxService.workload>> | null;
  /** Choices for the account and campaign filters. */
  options: { accounts: { id: string; name: string }[]; campaigns: { id: string; name: string }[] };
}

let lastOptions: AnalyticsReport["options"] = { accounts: [], campaigns: [] };

/** Filter choices from the last report. */
export function analyticsOptions(): AnalyticsReport["options"] {
  return lastOptions;
}

export const analyticsService = {
  async report(_actor: Actor, filters: AnalyticsFilters): Promise<AnalyticsReport> {
    const q = new URLSearchParams({ days: String(filters.days), accountId: filters.accountId, campaignId: filters.campaignId });
    const report = await api.get<AnalyticsReport>(`/analytics?${q}`);
    lastOptions = report.options;
    return report;
  },
};
