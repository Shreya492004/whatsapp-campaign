import type { BillingCycle, BillingSnapshot, PlanDefinition, PlanId, UsageItem } from "../types/billing";
import type { Actor } from "../types/team";
import { DAY, fromNow } from "../utils/time";
import { currentPlan, delay, newId, notify, now, recordAudit, requirePermission } from "./serviceUtils";
import { db, platform } from "./store";
import { seatsUsed } from "./teamService";

/**
 * Stand-in for /api/v1/subscription, /plans, /payments, /invoices, /usage.
 * Entitlements change only after the backend verifies the payment
 * provider's webhook signature (plan §6.9); the demo simulates that step.
 */

export const GB = 1024 ** 3;

export function usage(): UsageItem[] {
  const plan = currentPlan();
  return [
    { key: "teamMembers", label: "Team member seats", used: seatsUsed(), limit: plan.limits.teamMembers },
    { key: "whatsappAccounts", label: "WhatsApp accounts", used: db.accounts.length, limit: plan.limits.whatsappAccounts },
    { key: "storageGb", label: "File storage", used: db.storageUsedBytes / GB, limit: plan.limits.storageGb, unit: "gb" },
    { key: "workflows", label: "Automation workflows", used: db.workflows.length, limit: plan.limits.workflows },
    { key: "tags", label: "Tags", used: db.tags.length, limit: plan.limits.tags },
    { key: "customFields", label: "Custom fields", used: db.customFields.length, limit: plan.limits.customFields },
    { key: "segments", label: "Saved segments", used: db.segments.length, limit: plan.limits.segments },
  ];
}

/** Usage that would exceed a target plan's limits (shown before downgrading). */
export function overLimitFor(target: PlanDefinition): string[] {
  return usage()
    .filter((u) => {
      const limit = target.limits[u.key as keyof PlanDefinition["limits"]];
      return limit !== null && u.used > limit;
    })
    .map((u) => `${u.label}: using ${u.unit === "gb" ? `${u.used.toFixed(1)} GB` : u.used}, ${target.name} allows ${target.limits[u.key as keyof PlanDefinition["limits"]]}${u.unit === "gb" ? " GB" : ""}`);
}

function priceFor(plan: PlanDefinition, cycle: BillingCycle): number {
  return plan.price ? plan.price[cycle] : 0;
}

export const billingService = {
  async snapshot(actor: Actor): Promise<BillingSnapshot> {
    await delay();
    requirePermission(actor, "billing:view");
    return {
      subscription: structuredClone(db.subscription),
      plan: currentPlan(),
      plans: structuredClone(platform.plans.filter((p) => !p.archived).sort((a, b) => a.displayOrder - b.displayOrder)),
      invoices: structuredClone(db.invoices),
      usage: usage(),
    };
  },

  /**
   * Demo checkout. `outcome` stands in for the payment provider's verified
   * webhook: success applies the plan; failure records a failed invoice and
   * leaves entitlements untouched.
   */
  async changePlan(actor: Actor, planId: PlanId, cycle: BillingCycle, outcome: "success" | "failure"): Promise<void> {
    await delay(900);
    requirePermission(actor, "billing:manage");
    const target = platform.plans.find((p) => p.id === planId && !p.archived);
    if (!target) throw new Error("That plan isn't available.");
    if (!target.price) throw new Error("Enterprise is arranged with our sales team.");
    const amount = priceFor(target, cycle);
    const invoice = {
      id: newId("inv"),
      number: `ZEN-${new Date().getFullYear()}-${String(1100 + db.invoices.length).padStart(4, "0")}`,
      date: now(),
      description: `${target.name} plan · ${cycle}`,
      amount,
    };
    if (outcome === "failure") {
      db.invoices = [{ ...invoice, status: "failed" }, ...db.invoices];
      notify("billing", "Payment failed", `Your payment for the ${target.name} plan didn't go through. Your plan hasn't changed.`, "/app/billing");
      recordAudit(actor, "billing", `attempted to change plan to ${target.name}; payment failed`);
      throw new Error("The payment failed and your plan hasn't changed. Try another payment method.");
    }
    const previous = currentPlan().name;
    db.invoices = [{ ...invoice, status: "paid" }, ...db.invoices];
    db.subscription = {
      ...db.subscription,
      planId,
      cycle,
      status: "active",
      trialEndsAt: null,
      cancelAtPeriodEnd: false,
      currentPeriodEnd: fromNow((cycle === "yearly" ? 365 : 30) * DAY),
    };
    platform.paymentEvents = [
      { id: newId("pe"), orgId: db.id, orgName: db.business.name, type: "payment.succeeded", amount, at: now(), verified: true },
      ...platform.paymentEvents,
    ];
    notify("billing", "Plan updated", `You're now on the ${target.name} plan (${cycle}).`, "/app/billing");
    recordAudit(actor, "billing", `changed plan from ${previous} to ${target.name} (${cycle}) after verified payment`);
  },

  async setCancelAtPeriodEnd(actor: Actor, cancel: boolean): Promise<void> {
    await delay();
    requirePermission(actor, "billing:manage");
    db.subscription = { ...db.subscription, cancelAtPeriodEnd: cancel };
    recordAudit(actor, "billing", cancel ? "turned off auto-renewal" : "turned auto-renewal back on");
  },

  async retryPayment(actor: Actor): Promise<void> {
    await delay(800);
    requirePermission(actor, "billing:manage");
    const failed = db.invoices.find((i) => i.status === "failed");
    if (!failed) throw new Error("There's no failed payment to retry.");
    db.invoices = db.invoices.map((i) => (i.id === failed.id ? { ...i, status: "paid" } : i));
    if (db.subscription.status === "past_due") db.subscription = { ...db.subscription, status: "active" };
    recordAudit(actor, "billing", `paid invoice ${failed.number}`);
  },
};
