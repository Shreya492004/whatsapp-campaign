import sharedPlans from "../../../../shared/plans.json";
import type { PlanDefinition } from "../types/billing";

/**
 * Plan definitions from the project plan (§7.2), kept in shared/plans.json so
 * the API enforces the same limits. Super Admin edits these at runtime; the
 * file is only the starting data.
 *
 * PRICES ARE PLACEHOLDERS. The plan lists final prices, billing cycles,
 * currency and taxes as open decisions (§18). Replace before launch.
 */
export const CURRENCY: string = sharedPlans.currency;
export const PRICES_ARE_DRAFT: boolean = sharedPlans.pricesAreDraft;

export const seedPlans: PlanDefinition[] = sharedPlans.plans as PlanDefinition[];

const money = new Intl.NumberFormat("en-IN", { style: "currency", currency: CURRENCY, maximumFractionDigits: 0 });

export function formatMoney(amount: number): string {
  return money.format(amount);
}

export function formatLimit(value: number | null, unit = ""): string {
  if (value === null) return "Custom";
  return `${value}${unit}`;
}
