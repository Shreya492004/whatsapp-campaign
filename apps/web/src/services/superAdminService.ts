import type { PlanDefinition, PlanLimits, SubscriptionStatus } from "../types/billing";
import type { FeatureFlag, IntegrationIncident, Organization, PaymentEvent, QuotaAdjustment, SupportSession } from "../types/superAdmin";
import type { AuditEntry } from "../types/team";
import { HOUR, fromNow } from "../utils/time";
import { delay, newId, now } from "./serviceUtils";
import { platform, savePlatform } from "./superAdminStore";

/**
 * Stand-in for the protected /api/v1/super-admin endpoints. Super Admin is a
 * separate identity from tenant roles; every action needs a reason and is
 * audited. Support access is read-only and time-limited — no hidden backdoor.
 */

const STAFF = "Platform Admin";

function audit(action: string) {
  platform.platformAudit = [{ id: newId("pa"), actor: STAFF, action, at: now() }, ...platform.platformAudit];
  savePlatform();
}

/** The businesses Super Admin lists (local sample records). */
function allOrgs(): Organization[] {
  return platform.sampleOrganizations;
}

function requireReason(reason: string) {
  if (reason.trim().length < 10) throw new Error("Give a clear reason (at least 10 characters). It's stored in the audit log.");
}

export interface PlatformOverview {
  orgs: number;
  byStatus: Record<SubscriptionStatus, number>;
  verifiedRevenue30d: number;
  failedPayments30d: number;
  openIncidents: number;
  recentSignups: Organization[];
  queue: { name: string; waiting: number; failed: number; healthy: boolean }[];
}

export const superAdminService = {
  async overview(): Promise<PlatformOverview> {
    await delay();
    const orgs = allOrgs();
    const byStatus = { trial: 0, active: 0, past_due: 0, suspended: 0, cancelled: 0, expired: 0 } as Record<SubscriptionStatus, number>;
    orgs.forEach((o) => byStatus[o.status]++);
    const since = Date.now() - 30 * 24 * HOUR;
    const events = platform.paymentEvents.filter((e) => new Date(e.at).getTime() >= since);
    return {
      orgs: orgs.length,
      byStatus,
      // Only verified webhook events count toward revenue.
      verifiedRevenue30d: events
        .filter((e) => e.verified && (e.type === "payment.succeeded" || e.type === "subscription.renewed"))
        .reduce((s, e) => s + e.amount, 0),
      failedPayments30d: events.filter((e) => e.type === "payment.failed").length,
      openIncidents: platform.incidents.filter((i) => !i.resolved).length,
      recentSignups: [...orgs].sort((a, b) => b.createdAt.localeCompare(a.createdAt)).slice(0, 4),
      queue: [
        { name: "campaign-send", waiting: 0, failed: 0, healthy: true },
        { name: "webhook-events", waiting: 3, failed: 0, healthy: true },
        { name: "contact-import", waiting: 0, failed: 1, healthy: true },
        { name: "automation-runs", waiting: 12, failed: 0, healthy: true },
      ],
    };
  },

  async organizations(): Promise<Organization[]> {
    await delay();
    return structuredClone(allOrgs());
  },

  async setOrgStatus(orgId: string, status: "suspended" | "active", reason: string): Promise<void> {
    await delay();
    requireReason(reason);
    const org = allOrgs().find((o) => o.id === orgId);
    if (!org) throw new Error("Organization not found.");
    platform.sampleOrganizations = platform.sampleOrganizations.map((o) =>
      o.id === orgId ? { ...o, status, suspendedReason: status === "suspended" ? reason.trim() : null } : o,
    );
    audit(`${status === "suspended" ? "suspended" : "reactivated"} ${org.name}: ${reason.trim()}`);
  },

  async supportSessions(): Promise<SupportSession[]> {
    await delay();
    return structuredClone(platform.supportSessions);
  },

  async startSupport(orgId: string, reason: string): Promise<void> {
    await delay();
    requireReason(reason);
    const org = allOrgs().find((o) => o.id === orgId);
    if (!org) throw new Error("Organization not found.");
    platform.supportSessions = [
      { id: newId("sup"), orgId, orgName: org.name, staff: STAFF, reason: reason.trim(), scope: "read_only", startedAt: now(), expiresAt: fromNow(HOUR), endedAt: null },
      ...platform.supportSessions,
    ];
    audit(`started read-only support access to ${org.name} (1 hour): ${reason.trim()}`);
  },

  async endSupport(id: string): Promise<void> {
    await delay();
    const s = platform.supportSessions.find((x) => x.id === id);
    platform.supportSessions = platform.supportSessions.map((x) => (x.id === id ? { ...x, endedAt: now() } : x));
    if (s) audit(`ended support access to ${s.orgName}`);
  },

  async plans(): Promise<PlanDefinition[]> {
    await delay();
    return structuredClone([...platform.plans].sort((a, b) => a.displayOrder - b.displayOrder));
  },

  async savePlan(plan: PlanDefinition): Promise<void> {
    await delay();
    if (!plan.name.trim()) throw new Error("Plan name is required.");
    if (plan.price && (plan.price.monthly < 0 || plan.price.yearly < 0)) throw new Error("Prices can't be negative.");
    platform.plans = platform.plans.map((p) => (p.id === plan.id ? structuredClone(plan) : p));
    audit(`updated the ${plan.name} plan definition`);
  },

  async paymentEvents(): Promise<PaymentEvent[]> {
    await delay();
    return structuredClone(platform.paymentEvents);
  },

  async adjustQuota(orgId: string, field: keyof PlanLimits, to: number, reason: string): Promise<void> {
    await delay();
    requireReason(reason);
    if (!Number.isFinite(to) || to < 0) throw new Error("Enter a valid limit.");
    const org = allOrgs().find((o) => o.id === orgId);
    if (!org) throw new Error("Organization not found.");
    const plan = platform.plans.find((p) => p.id === org.planId);
    const from = plan ? plan.limits[field] : null;
    const entry: QuotaAdjustment = { id: newId("qa"), orgId, orgName: org.name, field, from, to, reason: reason.trim(), by: STAFF, at: now() };
    platform.quotaAdjustments = [entry, ...platform.quotaAdjustments];
    audit(`changed ${org.name} ${field} limit${from !== null ? ` from ${from}` : ""} to ${to}: ${reason.trim()}`);
  },

  async quotaAdjustments(): Promise<QuotaAdjustment[]> {
    await delay();
    return structuredClone(platform.quotaAdjustments);
  },

  async incidents(): Promise<IntegrationIncident[]> {
    await delay();
    return structuredClone(platform.incidents);
  },

  async resolveIncident(id: string): Promise<void> {
    await delay();
    platform.incidents = platform.incidents.map((i) => (i.id === id ? { ...i, resolved: true } : i));
    audit(`marked incident ${id} resolved`);
  },

  async flags(): Promise<FeatureFlag[]> {
    await delay();
    return structuredClone(platform.flags);
  },

  async setFlag(key: string, enabled: boolean): Promise<void> {
    await delay(150);
    platform.flags = platform.flags.map((f) => (f.key === key ? { ...f, enabled } : f));
    audit(`${enabled ? "enabled" : "disabled"} feature flag ${key}`);
  },

  async audit(): Promise<AuditEntry[]> {
    await delay();
    return structuredClone(platform.platformAudit);
  },
};
