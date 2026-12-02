import { seedPlans } from "../config/plans";
import {
  seedFlags,
  seedIncidents,
  seedOrganizations,
  seedPaymentEvents,
  seedPlatformAudit,
  seedSupportSessions,
} from "../data/seedSuperAdmin";
import type { PlanDefinition } from "../types/billing";
import type { FeatureFlag, IntegrationIncident, Organization, PaymentEvent, QuotaAdjustment, SupportSession } from "../types/superAdmin";
import type { AuditEntry } from "../types/team";
import { DAY } from "../utils/time";

/**
 * DEMO ONLY: Super Admin's local data. Super Admin is out of scope for the
 * API in this phase, so its panel keeps running on sample records saved in
 * localStorage. Every business screen uses the API; nothing here is shared
 * with them.
 */

export interface PlatformData {
  plans: PlanDefinition[];
  /** Sample businesses (the seeded Demo Company plus read-only examples). */
  sampleOrganizations: Organization[];
  paymentEvents: PaymentEvent[];
  supportSessions: SupportSession[];
  incidents: IntegrationIncident[];
  flags: FeatureFlag[];
  platformAudit: AuditEntry[];
  quotaAdjustments: QuotaAdjustment[];
}

const KEY = "zenvora.superadmin.v1";
const SESSION_KEY = "zenvora.session";
const clone = <T>(value: T): T => structuredClone(value);

/** The seeded Demo Company, as Super Admin lists it. */
const demoCompany: Organization = {
  id: "00000000-0000-4000-8000-000000000001",
  name: "Demo Company",
  ownerEmail: "taylor@zenvora-demo.com",
  planId: "growth",
  status: "active",
  createdAt: new Date(Date.now() - 200 * DAY).toISOString(),
  members: 5,
  seatLimit: 5,
  whatsappAccounts: 2,
  whatsappHealthy: false,
  storageUsedGb: 1.84,
  campaignsThisMonth: 2,
  suspendedReason: null,
};

function seed(): PlatformData {
  return {
    plans: clone(seedPlans),
    sampleOrganizations: [clone(demoCompany), ...clone(seedOrganizations)],
    paymentEvents: clone(seedPaymentEvents),
    supportSessions: clone(seedSupportSessions),
    incidents: clone(seedIncidents),
    flags: clone(seedFlags),
    platformAudit: clone(seedPlatformAudit),
    quotaAdjustments: [],
  };
}

function load(): PlatformData {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return JSON.parse(raw) as PlatformData;
  } catch {
    // Unreadable: start from the sample data.
  }
  return seed();
}

export const platform: PlatformData = load();

let resetting = false;

/** Saves Super Admin's local data (called after each change). */
export function savePlatform() {
  if (resetting) return;
  try {
    localStorage.setItem(KEY, JSON.stringify(platform));
  } catch {
    // Storage full or unavailable: keep working in memory.
  }
}

/** Restores Super Admin's sample data and signs out. Business data lives in the API (`npm run db:seed`). */
export function resetDemoData() {
  resetting = true;
  try {
    localStorage.removeItem(KEY);
    localStorage.removeItem("zenvora.demo.v2");
    sessionStorage.removeItem(SESSION_KEY);
  } finally {
    window.location.assign("/login");
  }
}
