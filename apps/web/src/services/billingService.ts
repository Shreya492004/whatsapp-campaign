import type { BillingCycle, BillingSnapshot, PlanDefinition, PlanId, UsageItem } from "../types/billing";
import type { Actor } from "../types/team";
import { api } from "./apiClient";

/**
 * /api/v1/billing. Entitlements change only after the server verifies the
 * payment provider's signed webhook. In development the provider is fake and
 * the checkout's outcome is played by the server's simulate endpoint, which
 * sends a signed webhook through the same check.
 */

export const GB = 1024 ** 3;

interface Checkout {
  id: string;
  status: "pending" | "succeeded" | "failed";
  redirectUrl: string | null;
}

/** The last snapshot, for synchronous readers (dashboard alerts, downgrade warnings). */
let cache: BillingSnapshot | null = null;

export function usage(): UsageItem[] {
  return structuredClone(cache?.usage ?? []);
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

/** Finishes a checkout: the provider's page when live, the simulated webhook in development. */
async function complete(checkout: Checkout, outcome: "success" | "failure"): Promise<Checkout> {
  if (checkout.redirectUrl) {
    window.location.assign(checkout.redirectUrl);
    return new Promise(() => {});
  }
  return api.post<Checkout>(`/billing/checkouts/${encodeURIComponent(checkout.id)}/simulate`, { outcome });
}

export const billingService = {
  async snapshot(_actor: Actor): Promise<BillingSnapshot> {
    cache = await api.get<BillingSnapshot>("/billing");
    return structuredClone(cache);
  },

  /**
   * Checkout. `outcome` stands in for the provider's verified webhook in
   * development: success applies the plan; failure records a failed invoice
   * and leaves entitlements untouched.
   */
  async changePlan(_actor: Actor, planId: PlanId, cycle: BillingCycle, outcome: "success" | "failure"): Promise<void> {
    const checkout = await api.post<Checkout>("/billing/checkouts", { planId, cycle });
    const done = await complete(checkout, outcome);
    if (done.status === "failed") throw new Error("The payment failed and your plan hasn't changed. Try another payment method.");
  },

  async setCancelAtPeriodEnd(_actor: Actor, cancel: boolean): Promise<void> {
    await api.put("/billing/auto-renew", { cancelAtPeriodEnd: cancel });
  },

  async retryPayment(_actor: Actor): Promise<void> {
    const checkout = await api.post<Checkout>("/billing/retry");
    const done = await complete(checkout, "success");
    if (done.status === "failed") throw new Error("The payment failed. Try another payment method.");
  },
};
