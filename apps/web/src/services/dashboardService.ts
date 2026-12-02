import type { Campaign } from "../types/campaigns";
import type { Actor, AuditEntry } from "../types/team";
import type { UsageItem } from "../types/billing";
import { api } from "./apiClient";

/**
 * /api/v1/dashboard (plan §6.11): aggregates from the other modules' data,
 * filtered on the server by what the viewer's role may see.
 */
export interface DashboardAlert {
  tone: "danger" | "warning" | "info";
  text: string;
  link: string;
}

export interface OnboardingStep {
  id: string;
  title: string;
  detail: string;
  action: string;
  link: string;
  done: boolean;
}

let onboardingCache: OnboardingStep[] | null = null;

/** Setup steps from the last load (the layout refreshes them). */
export function onboardingSteps(): OnboardingStep[] {
  return onboardingCache ?? [];
}

export async function loadOnboarding(): Promise<void> {
  onboardingCache = await api.get<OnboardingStep[] | null>("/dashboard/onboarding");
}

export interface DashboardData {
  onboarding: OnboardingStep[] | null;
  accounts: { connected: number; total: number } | null;
  contacts: { total: number; optedIn: number } | null;
  campaignsThisMonth: number | null;
  messages: { sent: number; delivered: number; read: number; failed: number } | null;
  recentCampaigns: Campaign[] | null;
  recentConversations: { id: string; name: string; preview: string; at: string; status: string; unread: number }[] | null;
  myInbox: { open: number; pending: number; resolvedToday: number; unassigned: number; avgFirstResponseMs: number | null } | null;
  templates: { approved: number; pending: number; rejected: number } | null;
  teamActivity: AuditEntry[] | null;
  automation: { active: number; total: number } | null;
  plan: { name: string; status: string; renews: string; usage: UsageItem[] } | null;
  alerts: DashboardAlert[];
}

export const dashboardService = {
  async overview(_actor: Actor): Promise<DashboardData> {
    const data = await api.get<DashboardData>("/dashboard");
    if (data.onboarding) onboardingCache = data.onboarding;
    return data;
  },
};
