import { hasPermission } from "../config/permissions";
import type { Campaign } from "../types/campaigns";
import type { Actor, AuditEntry } from "../types/team";
import type { UsageItem } from "../types/billing";
import { DAY } from "../utils/time";
import { usage } from "./billingService";
import { campaignsService } from "./campaignsService";
import { inboxService } from "./inboxService";
import { currentPlan, delay, listAudit } from "./serviceUtils";
import { db } from "./store";

/**
 * Dashboard aggregates (plan §6.11) built from the other modules' real data,
 * filtered by what the viewer's role may see.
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

/** Setup steps every new business goes through, computed from its own data. */
function onboardingSteps(): OnboardingStep[] {
  return [
    {
      id: "whatsapp",
      title: "Connect your WhatsApp Business number",
      detail: "Authorize your number through Meta. You never share your Meta password.",
      action: "Connect",
      link: "/app/whatsapp",
      done: db.accounts.some((a) => a.status === "connected"),
    },
    {
      id: "contacts",
      title: "Add your contacts",
      detail: "Import a CSV or add people who agreed to hear from you.",
      action: "Add contacts",
      link: "/app/contacts",
      done: db.contacts.length > 0,
    },
    {
      id: "team",
      title: "Invite a teammate",
      detail: "Each person gets their own login and role.",
      action: "Invite",
      link: "/app/team",
      done: db.members.length > 1 || db.invitations.some((i) => i.status === "pending" || i.status === "accepted"),
    },
    {
      id: "template",
      title: "Submit your first template",
      detail: "Start from the template library or write your own.",
      action: "Open templates",
      link: "/app/templates",
      done: db.templates.some((t) => t.status !== "draft"),
    },
    {
      id: "campaign",
      title: "Send your first campaign",
      detail: "Message an opted-in audience with an approved template.",
      action: "New campaign",
      link: "/app/campaigns/new",
      done: db.campaigns.some((c) => c.status !== "draft"),
    },
  ];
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
  async overview(actor: Actor): Promise<DashboardData> {
    await campaignsService.list(actor).catch(() => undefined); // advances live campaigns
    await delay(150);
    const can = (p: Parameters<typeof hasPermission>[1]) => hasPermission(actor.role, p);
    const monthStart = new Date();
    monthStart.setDate(1);
    monthStart.setHours(0, 0, 0, 0);
    const last30 = Date.now() - 30 * DAY;
    const recent = db.recipients.filter((r) => new Date(r.updatedAt).getTime() >= last30);

    const alerts: DashboardAlert[] = [];
    if (can("whatsapp:view")) {
      for (const a of db.accounts.filter((x) => x.status === "error")) {
        alerts.push({ tone: "danger", text: `${a.displayName} lost its connection to Meta.`, link: "/app/whatsapp" });
      }
    }
    if (can("templates:view")) {
      const rejected = db.templates.filter((t) => t.status === "rejected" || t.status === "paused").length;
      if (rejected) alerts.push({ tone: "warning", text: `${rejected} template${rejected > 1 ? "s were" : " was"} rejected or paused by Meta.`, link: "/app/templates" });
    }
    if (can("billing:view")) {
      if (db.subscription.status === "past_due") alerts.push({ tone: "danger", text: "Your last payment failed.", link: "/app/billing" });
      const storage = usage().find((u) => u.key === "storageGb");
      if (storage?.limit && storage.used / storage.limit > 0.8) alerts.push({ tone: "warning", text: "Storage is over 80% used.", link: "/app/billing" });
    }

    const visibleConvs = db.conversations.filter((c) => can("inbox:all") || c.assigneeId === actor.id || c.assigneeId === null);
    const myWork = inboxService.workload([actor.id])[0];
    const today = new Date().toISOString().slice(0, 10);

    return {
      onboarding: can("team:invite") && can("whatsapp:connect") ? onboardingSteps() : null,
      accounts: can("whatsapp:view") ? { connected: db.accounts.filter((a) => a.status === "connected").length, total: db.accounts.length } : null,
      contacts: can("contacts:view") ? { total: db.contacts.length, optedIn: db.contacts.filter((c) => c.consent === "opted_in").length } : null,
      campaignsThisMonth: can("campaigns:view")
        ? db.campaigns.filter((c) => c.startedAt && new Date(c.startedAt) >= monthStart).length
        : null,
      messages: can("analytics:view")
        ? {
            sent: recent.filter((r) => r.status !== "queued" && r.status !== "failed").length,
            delivered: recent.filter((r) => r.status === "delivered" || r.status === "read").length,
            read: recent.filter((r) => r.status === "read").length,
            failed: recent.filter((r) => r.status === "failed").length,
          }
        : null,
      recentCampaigns: can("campaigns:view")
        ? structuredClone([...db.campaigns].sort((a, b) => b.createdAt.localeCompare(a.createdAt)).slice(0, 5))
        : null,
      recentConversations: can("inbox:view")
        ? visibleConvs
            .filter((c) => c.status !== "resolved")
            .sort((a, b) => b.lastMessageAt.localeCompare(a.lastMessageAt))
            .slice(0, 5)
            .map((c) => ({
              id: c.id,
              name: db.contacts.find((x) => x.id === c.contactId)?.name ?? "Unknown",
              preview: c.lastMessagePreview,
              at: c.lastMessageAt,
              status: c.status,
              unread: c.unread,
            }))
        : null,
      myInbox: actor.role === "agent"
        ? {
            open: db.conversations.filter((c) => c.assigneeId === actor.id && c.status === "open").length,
            pending: db.conversations.filter((c) => c.assigneeId === actor.id && c.status === "pending").length,
            resolvedToday: db.conversations.filter((c) => c.assigneeId === actor.id && c.resolvedAt?.startsWith(today)).length,
            unassigned: db.conversations.filter((c) => c.assigneeId === null && c.status !== "resolved").length,
            avgFirstResponseMs: myWork?.avgFirstResponseMs ?? null,
          }
        : null,
      templates: can("templates:view")
        ? {
            approved: db.templates.filter((t) => t.status === "approved").length,
            pending: db.templates.filter((t) => t.status === "pending").length,
            rejected: db.templates.filter((t) => t.status === "rejected" || t.status === "paused").length,
          }
        : null,
      teamActivity: can("team:audit") ? listAudit().slice(0, 6) : null,
      automation: can("automation:view") ? { active: db.workflows.filter((w) => w.enabled).length, total: db.workflows.length } : null,
      plan: can("billing:view")
        ? { name: currentPlan().name, status: db.subscription.status, renews: db.subscription.currentPeriodEnd, usage: usage() }
        : null,
      alerts,
    };
  },
};
