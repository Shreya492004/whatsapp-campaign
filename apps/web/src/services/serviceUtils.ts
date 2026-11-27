import { hasPermission, type Permission } from "../config/permissions";
import type { PlanDefinition } from "../types/billing";
import type { Actor } from "../types/team";
import { db, platform, type TenantData } from "./store";

/** Simulated network latency so loading states are visible. */
export const delay = (ms = 250) => new Promise((resolve) => setTimeout(resolve, ms));

export const newId = (prefix: string) => `${prefix}${crypto.randomUUID().slice(0, 8)}`;

export const now = () => new Date().toISOString();

export function requirePermission(actor: Actor, permission: Permission) {
  if (!hasPermission(actor.role, permission)) {
    throw new Error("You don't have permission to do that.");
  }
}

export function recordAudit(actor: Actor | string, resource: string, action: string) {
  const name = typeof actor === "string" ? actor : actor.name;
  db.audit = [{ id: newId("au"), actor: name, action, resource, at: now() }, ...db.audit];
}

export function listAudit(resource?: string) {
  return structuredClone(resource ? db.audit.filter((a) => a.resource === resource) : db.audit);
}

/** A business's plan with its Super Admin quota overrides applied. */
export function planFor(tenant: TenantData): PlanDefinition {
  const plan = platform.plans.find((p) => p.id === tenant.subscription.planId);
  if (!plan) throw new Error("Subscription plan not found.");
  return { ...plan, limits: { ...plan.limits, ...tenant.limitOverrides } };
}

/** The active organization's current plan (entitlements and limits). */
export function currentPlan(): PlanDefinition {
  return planFor(db);
}

/**
 * Throws when a quota is used up. `limit` null means custom/unlimited.
 * Downgrades keep existing data; only new over-limit actions are blocked.
 */
export function requireQuota(used: number, limit: number | null, what: string) {
  if (limit !== null && used >= limit) {
    throw new Error(`Your ${currentPlan().name} plan allows ${limit} ${what}. Remove one or upgrade to add more.`);
  }
}

/** Resource-state check: sending is blocked when the subscription isn't in good standing. */
export function requireActiveSubscription() {
  const status = db.subscription.status;
  if (status === "suspended" || status === "expired" || status === "cancelled") {
    throw new Error(`Your subscription is ${status}. Sending is paused until it's active again.`);
  }
}

export function notify(kind: import("../types/settings").NotificationKind, title: string, body: string, link: string | null) {
  db.notifications = [{ id: newId("nt"), kind, title, body, at: now(), link, readBy: [] }, ...db.notifications];
}
