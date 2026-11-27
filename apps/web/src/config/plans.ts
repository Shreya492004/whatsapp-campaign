import type { PlanDefinition } from "../types/billing";

/**
 * Plan definitions from the project plan (§7.2). Super Admin edits these at
 * runtime; this file is only the starting data.
 *
 * PRICES ARE PLACEHOLDERS. The plan lists final prices, billing cycles,
 * currency and taxes as open decisions (§18). Replace before launch.
 */
export const CURRENCY = "INR";
export const PRICES_ARE_DRAFT = true;

export const seedPlans: PlanDefinition[] = [
  {
    id: "starter",
    name: "Starter",
    tagline: "For small teams sending their first campaigns.",
    price: { monthly: 1499, yearly: 14990 },
    limits: { whatsappAccounts: 1, teamMembers: 2, customFields: 5, tags: 10, segments: 2, storageGb: 1, workflows: 1 },
    features: {
      campaignScheduling: false,
      campaignAllowance: "Basic",
      teamInbox: "Basic",
      analytics: "Basic",
      csvExport: "limited",
      apiAccess: "Not included",
      support: "Standard",
    },
    trialDays: 14,
    archived: false,
    displayOrder: 1,
  },
  {
    id: "growth",
    name: "Growth",
    tagline: "For growing businesses running regular campaigns.",
    price: { monthly: 3999, yearly: 39990 },
    limits: { whatsappAccounts: 2, teamMembers: 5, customFields: 20, tags: 50, segments: 10, storageGb: 5, workflows: 5 },
    features: {
      campaignScheduling: true,
      campaignAllowance: "Higher",
      teamInbox: "Standard",
      analytics: "Campaign reports",
      csvExport: "full",
      apiAccess: "Optional add-on",
      support: "Priority option",
    },
    trialDays: 14,
    archived: false,
    displayOrder: 2,
  },
  {
    id: "pro",
    name: "Pro",
    tagline: "For larger teams with multiple numbers and automation.",
    price: { monthly: 8999, yearly: 89990 },
    limits: { whatsappAccounts: 5, teamMembers: 15, customFields: 50, tags: 100, segments: 25, storageGb: 20, workflows: 25 },
    features: {
      campaignScheduling: true,
      campaignAllowance: "Higher",
      teamInbox: "Advanced",
      analytics: "Advanced",
      csvExport: "full",
      apiAccess: "Included",
      support: "Priority",
    },
    trialDays: 14,
    archived: false,
    displayOrder: 3,
  },
  {
    id: "enterprise",
    name: "Enterprise",
    tagline: "Custom limits, agreed SLA and dedicated onboarding.",
    price: null,
    limits: {
      whatsappAccounts: null,
      teamMembers: null,
      customFields: null,
      tags: null,
      segments: null,
      storageGb: null,
      workflows: null,
    },
    features: {
      campaignScheduling: true,
      campaignAllowance: "Custom",
      teamInbox: "Custom",
      analytics: "Custom",
      csvExport: "full",
      apiAccess: "Custom",
      support: "Agreed SLA",
    },
    trialDays: 0,
    archived: false,
    displayOrder: 4,
  },
];

const money = new Intl.NumberFormat("en-IN", { style: "currency", currency: CURRENCY, maximumFractionDigits: 0 });

export function formatMoney(amount: number): string {
  return money.format(amount);
}

export function formatLimit(value: number | null, unit = ""): string {
  if (value === null) return "Custom";
  return `${value}${unit}`;
}
