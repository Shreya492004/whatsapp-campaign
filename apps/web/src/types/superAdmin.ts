import type { PlanId, SubscriptionStatus } from "./billing";

export interface Organization {
  id: string;
  name: string;
  ownerEmail: string;
  planId: PlanId;
  status: SubscriptionStatus;
  createdAt: string;
  members: number;
  seatLimit: number | null;
  whatsappAccounts: number;
  whatsappHealthy: boolean;
  storageUsedGb: number;
  campaignsThisMonth: number;
  suspendedReason: string | null;
}

export interface PaymentEvent {
  id: string;
  orgId: string;
  orgName: string;
  type: "payment.succeeded" | "payment.failed" | "subscription.renewed" | "refund.issued";
  amount: number;
  at: string;
  verified: boolean;
}

export interface SupportSession {
  id: string;
  orgId: string;
  orgName: string;
  staff: string;
  reason: string;
  scope: "read_only";
  startedAt: string;
  expiresAt: string;
  endedAt: string | null;
}

export interface IntegrationIncident {
  id: string;
  orgName: string;
  kind: "webhook" | "queue" | "whatsapp";
  message: string;
  at: string;
  resolved: boolean;
}

export interface FeatureFlag {
  key: string;
  label: string;
  description: string;
  enabled: boolean;
}

export interface QuotaAdjustment {
  id: string;
  orgId: string;
  orgName: string;
  field: string;
  from: number | null;
  to: number;
  reason: string;
  by: string;
  at: string;
}
