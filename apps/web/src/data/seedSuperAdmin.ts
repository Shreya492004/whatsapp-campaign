import type { FeatureFlag, IntegrationIncident, Organization, PaymentEvent, SupportSession } from "../types/superAdmin";
import type { AuditEntry } from "../types/team";
import { DAY, HOUR, MINUTE, ago } from "../utils/time";

/** Other tenants on the platform. The demo tenant is added live from the org store. */
export const seedOrganizations: Organization[] = [
  { id: "org2", name: "Bloom Florists", ownerEmail: "owner@bloom.example", planId: "starter", status: "active", createdAt: ago(210 * DAY), members: 2, seatLimit: 2, whatsappAccounts: 1, whatsappHealthy: true, storageUsedGb: 0.4, campaignsThisMonth: 3, suspendedReason: null },
  { id: "org3", name: "Northstar Academy", ownerEmail: "admin@northstar.example", planId: "pro", status: "active", createdAt: ago(400 * DAY), members: 12, seatLimit: 15, whatsappAccounts: 4, whatsappHealthy: true, storageUsedGb: 11.2, campaignsThisMonth: 28, suspendedReason: null },
  { id: "org4", name: "Urban Kicks", ownerEmail: "ops@urbankicks.example", planId: "growth", status: "past_due", createdAt: ago(150 * DAY), members: 5, seatLimit: 5, whatsappAccounts: 2, whatsappHealthy: false, storageUsedGb: 3.9, campaignsThisMonth: 9, suspendedReason: null },
  { id: "org5", name: "CareFirst Clinics", ownerEmail: "it@carefirst.example", planId: "enterprise", status: "active", createdAt: ago(520 * DAY), members: 48, seatLimit: null, whatsappAccounts: 9, whatsappHealthy: true, storageUsedGb: 64.5, campaignsThisMonth: 61, suspendedReason: null },
  { id: "org6", name: "Spice Route Foods", ownerEmail: "hello@spiceroute.example", planId: "growth", status: "trial", createdAt: ago(6 * DAY), members: 1, seatLimit: 5, whatsappAccounts: 0, whatsappHealthy: true, storageUsedGb: 0.01, campaignsThisMonth: 0, suspendedReason: null },
  { id: "org7", name: "QuickFix Repairs", ownerEmail: "boss@quickfix.example", planId: "starter", status: "suspended", createdAt: ago(300 * DAY), members: 2, seatLimit: 2, whatsappAccounts: 1, whatsappHealthy: false, storageUsedGb: 0.9, campaignsThisMonth: 0, suspendedReason: "Repeated spam reports from recipients (Meta quality: Low)." },
  { id: "org8", name: "Lotus Realty", ownerEmail: "sales@lotusrealty.example", planId: "pro", status: "cancelled", createdAt: ago(380 * DAY), members: 0, seatLimit: 15, whatsappAccounts: 0, whatsappHealthy: true, storageUsedGb: 2.1, campaignsThisMonth: 0, suspendedReason: null },
];

export const seedPaymentEvents: PaymentEvent[] = [
  { id: "pe1", orgId: "org3", orgName: "Northstar Academy", type: "payment.succeeded", amount: 8999, at: ago(2 * HOUR), verified: true },
  { id: "pe2", orgId: "org4", orgName: "Urban Kicks", type: "payment.failed", amount: 3999, at: ago(1 * DAY), verified: true },
  { id: "pe3", orgId: "00000000-0000-4000-8000-000000000001", orgName: "Demo Company", type: "subscription.renewed", amount: 3999, at: ago(18 * DAY), verified: true },
  { id: "pe4", orgId: "org2", orgName: "Bloom Florists", type: "payment.succeeded", amount: 1499, at: ago(9 * DAY), verified: true },
  { id: "pe5", orgId: "org8", orgName: "Lotus Realty", type: "refund.issued", amount: 8999, at: ago(40 * DAY), verified: true },
  { id: "pe6", orgId: "org4", orgName: "Urban Kicks", type: "payment.succeeded", amount: 3999, at: ago(3 * MINUTE), verified: false },
];

export const seedSupportSessions: SupportSession[] = [
  { id: "sup1", orgId: "org4", orgName: "Urban Kicks", staff: "Riya (Support)", reason: "Customer reported webhook delays (ticket #4821).", scope: "read_only", startedAt: ago(40 * MINUTE), expiresAt: ago(-20 * MINUTE), endedAt: null },
  { id: "sup2", orgId: "org3", orgName: "Northstar Academy", staff: "Riya (Support)", reason: "Help with CSV import mapping (ticket #4790).", scope: "read_only", startedAt: ago(3 * DAY), expiresAt: ago(3 * DAY - HOUR), endedAt: ago(3 * DAY - 40 * MINUTE) },
];

export const seedIncidents: IntegrationIncident[] = [
  { id: "inc1", orgName: "Urban Kicks", kind: "whatsapp", message: "Phone number quality dropped to Low; messaging limit reduced.", at: ago(5 * HOUR), resolved: false },
  { id: "inc2", orgName: "Demo Company", kind: "whatsapp", message: "Access token revoked for Demo Support (error 190).", at: ago(3 * DAY), resolved: false },
  { id: "inc3", orgName: "All tenants", kind: "queue", message: "campaign-send queue backlog above 10,000 jobs for 6 minutes.", at: ago(2 * DAY), resolved: true },
  { id: "inc4", orgName: "Northstar Academy", kind: "webhook", message: "12 webhook deliveries failed signature verification and were rejected.", at: ago(6 * DAY), resolved: true },
];

export const seedFlags: FeatureFlag[] = [
  { key: "visual_workflow_builder", label: "Visual workflow builder", description: "Drag-and-drop automation builder (planned after MVP).", enabled: false },
  { key: "public_api", label: "Public API", description: "Allow API keys for plans that include API access.", enabled: true },
  { key: "new_signups", label: "Accept new sign-ups", description: "Turn off to pause registrations during incidents.", enabled: true },
  { key: "mfa_enforcement", label: "Require MFA for owners", description: "Force multi-factor authentication for organization owners.", enabled: false },
];

export const seedPlatformAudit: AuditEntry[] = [
  { id: "pa3", actor: "Riya (Support)", action: "started read-only support access to Urban Kicks", at: ago(40 * MINUTE) },
  { id: "pa2", actor: "Platform Admin", action: "suspended QuickFix Repairs: repeated spam reports", at: ago(20 * DAY) },
  { id: "pa1", actor: "Platform Admin", action: "raised Northstar Academy storage limit from 20 GB to 30 GB", at: ago(45 * DAY) },
];
