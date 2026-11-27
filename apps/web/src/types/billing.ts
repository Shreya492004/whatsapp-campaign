export type PlanId = "starter" | "growth" | "pro" | "enterprise";
export type BillingCycle = "monthly" | "yearly";
export type SubscriptionStatus = "trial" | "active" | "past_due" | "suspended" | "cancelled" | "expired";

/** null means "Custom" (Enterprise, agreed per contract). */
export interface PlanLimits {
  whatsappAccounts: number | null;
  teamMembers: number | null;
  customFields: number | null;
  tags: number | null;
  segments: number | null;
  storageGb: number | null;
  workflows: number | null;
}

export interface PlanFeatures {
  campaignScheduling: boolean;
  campaignAllowance: string;
  teamInbox: string;
  analytics: string;
  csvExport: "limited" | "full";
  apiAccess: string;
  support: string;
}

export interface PlanDefinition {
  id: PlanId;
  name: string;
  tagline: string;
  /** Draft prices; null = "Contact sales". */
  price: { monthly: number; yearly: number } | null;
  limits: PlanLimits;
  features: PlanFeatures;
  trialDays: number;
  archived: boolean;
  displayOrder: number;
}

export interface Subscription {
  planId: PlanId;
  status: SubscriptionStatus;
  cycle: BillingCycle;
  currentPeriodEnd: string;
  cancelAtPeriodEnd: boolean;
  trialEndsAt: string | null;
}

export type InvoiceStatus = "paid" | "failed" | "refunded";

export interface Invoice {
  id: string;
  number: string;
  date: string;
  description: string;
  amount: number;
  status: InvoiceStatus;
}

export interface UsageItem {
  key: string;
  label: string;
  used: number;
  limit: number | null;
  unit?: "gb";
}

export interface BillingSnapshot {
  subscription: Subscription;
  plan: PlanDefinition;
  plans: PlanDefinition[];
  invoices: Invoice[];
  usage: UsageItem[];
}
