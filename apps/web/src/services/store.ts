import { seedPlans } from "../config/plans";
import { seedCampaigns } from "../data/seedCampaigns";
import { seedContacts, seedCustomFields, seedSegments, seedTags } from "../data/seedContacts";
import { seedConversations, seedMessages, seedNotes } from "../data/seedInbox";
import {
  defaultNotificationPrefs,
  seedAudit,
  seedBusinessProfile,
  seedInvoices,
  seedNotifications,
  seedSessions,
  seedSubscription,
  seedWorkflowRuns,
  seedWorkflows,
} from "../data/seedMisc";
import { seedInvitations, seedMembers } from "../data/mockTeam";
import { seedAccounts } from "../data/mockWhatsApp";
import {
  seedFlags,
  seedIncidents,
  seedOrganizations,
  seedPaymentEvents,
  seedPlatformAudit,
  seedSupportSessions,
} from "../data/seedSuperAdmin";
import { seedTemplates } from "../data/seedTemplates";
import type { Workflow, WorkflowRun } from "../types/automation";
import type { Invoice, PlanDefinition, PlanLimits, Subscription } from "../types/billing";
import type { Campaign, CampaignRecipient } from "../types/campaigns";
import type { Contact, CustomField, Segment, Tag } from "../types/contacts";
import type { Conversation, ConversationNote, Message } from "../types/inbox";
import type { AppNotification, BusinessProfile, NotificationPrefs, PersonalProfile, Preferences, UserSession } from "../types/settings";
import type { FeatureFlag, IntegrationIncident, Organization, PaymentEvent, QuotaAdjustment, SupportSession } from "../types/superAdmin";
import type { AuditEntry, Invitation, Member } from "../types/team";
import type { MessageTemplate } from "../types/templates";
import type { WhatsAppAccount } from "../types/whatsapp";
import { BROWSER_TIMEZONE, DAY, fromNow } from "../utils/time";
import { isEligible, resolveAudience } from "./audience";
import { advanceRecipients, buildRecipients, computeStats } from "./campaignEngine";
import { loadSnapshot, saveSnapshot } from "./persistence";

/**
 * The demo's in-memory database, shaped like the multi-tenant backend:
 * `platform` holds Zenvora-wide data (plans, payments, Super Admin records)
 * and `tenants` holds one isolated data set per business. Services read the
 * active business through `db`, which points at exactly one tenant at a
 * time, so one business can never see another's records.
 *
 * Collections are reassigned rather than mutated in place so snapshots
 * handed to React stay stable.
 */

/** Everything that belongs to one business (organization_id scope in the API). */
export interface TenantData {
  id: string;
  createdAt: string;
  members: Member[];
  invitations: Invitation[];
  accounts: WhatsAppAccount[];
  audit: AuditEntry[];
  contacts: Contact[];
  tags: Tag[];
  customFields: CustomField[];
  segments: Segment[];
  templates: MessageTemplate[];
  campaigns: Campaign[];
  recipients: CampaignRecipient[];
  usedIdempotencyKeys: string[];
  pausedAt: Record<string, number>;
  conversations: Conversation[];
  messages: Message[];
  notes: ConversationNote[];
  workflows: Workflow[];
  workflowRuns: WorkflowRun[];
  subscription: Subscription;
  invoices: Invoice[];
  /** Bytes used by logos, media, imports and exports (plan §7.4). */
  storageUsedBytes: number;
  /** Quota adjustments made by Super Admin for this business only. */
  limitOverrides: Partial<PlanLimits>;
  suspendedReason: string | null;
  business: BusinessProfile;
  profiles: Record<string, PersonalProfile>;
  preferences: Record<string, Preferences>;
  notificationPrefs: Record<string, NotificationPrefs>;
  sessions: UserSession[];
  notifications: AppNotification[];
}

/** Zenvora-wide data managed by Super Admin. */
export interface PlatformData {
  plans: PlanDefinition[];
  /** Read-only sample tenants that make the Super Admin panel look populated. */
  sampleOrganizations: Organization[];
  paymentEvents: PaymentEvent[];
  supportSessions: SupportSession[];
  incidents: IntegrationIncident[];
  flags: FeatureFlag[];
  platformAudit: AuditEntry[];
  quotaAdjustments: QuotaAdjustment[];
}

interface StoreState {
  tenants: Record<string, TenantData>;
  platform: PlatformData;
}

export const DEMO_ORG_ID = "org1";
// Bump when seed data or the store shape changes, so old saved copies are discarded.
const STORE_VERSION = 5;
const clone = <T>(value: T): T => structuredClone(value);

function seedDemoTenant(): TenantData {
  const tenant: TenantData = {
    id: DEMO_ORG_ID,
    createdAt: seedMembers[0].joinedAt,
    members: clone(seedMembers),
    invitations: clone(seedInvitations),
    accounts: clone(seedAccounts),
    audit: clone(seedAudit),
    contacts: clone(seedContacts),
    tags: clone(seedTags),
    customFields: clone(seedCustomFields),
    segments: clone(seedSegments),
    templates: clone(seedTemplates),
    campaigns: clone(seedCampaigns),
    recipients: [],
    usedIdempotencyKeys: [],
    pausedAt: {},
    conversations: clone(seedConversations),
    messages: clone(seedMessages),
    notes: clone(seedNotes),
    workflows: clone(seedWorkflows),
    workflowRuns: clone(seedWorkflowRuns),
    subscription: clone(seedSubscription),
    invoices: clone(seedInvoices),
    storageUsedBytes: 1.84 * 1024 ** 3,
    limitOverrides: {},
    suspendedReason: null,
    business: clone(seedBusinessProfile),
    profiles: {},
    preferences: {},
    notificationPrefs: {},
    sessions: clone(seedSessions),
    notifications: clone(seedNotifications),
  };
  // Generate recipients and final stats for campaigns that already ran.
  for (const campaign of tenant.campaigns) {
    if (campaign.status !== "completed") continue;
    const matched = resolveAudience(campaign.audience, tenant.contacts, tenant.segments);
    const eligible = matched.filter(isEligible);
    const recipients = advanceRecipients(campaign, buildRecipients(campaign, eligible));
    tenant.recipients.push(...recipients);
    campaign.stats = computeStats(recipients, matched.length - eligible.length);
  }
  return tenant;
}

function seedState(): StoreState {
  return {
    tenants: { [DEMO_ORG_ID]: seedDemoTenant() },
    platform: {
      plans: clone(seedPlans),
      sampleOrganizations: clone(seedOrganizations),
      paymentEvents: clone(seedPaymentEvents),
      supportSessions: clone(seedSupportSessions),
      incidents: clone(seedIncidents),
      flags: clone(seedFlags),
      platformAudit: clone(seedPlatformAudit),
      quotaAdjustments: [],
    },
  };
}

const state: StoreState = loadSnapshot<StoreState>(STORE_VERSION) ?? seedState();

export const platform: PlatformData = state.platform;

/** The active business. Reassigned by selectTenant (ES modules share the live binding). */
export let db: TenantData = state.tenants[DEMO_ORG_ID] ?? Object.values(state.tenants)[0];

export function selectTenant(orgId: string): boolean {
  const tenant = state.tenants[orgId];
  if (!tenant) return false;
  db = tenant;
  return true;
}

export function tenantExists(orgId: string): boolean {
  return orgId in state.tenants;
}

export function allTenants(): TenantData[] {
  return Object.values(state.tenants);
}

export function tenantById(orgId: string): TenantData | undefined {
  return state.tenants[orgId];
}

export function saveNow() {
  saveSnapshot(STORE_VERSION, state);
}

// Persist the demo store periodically and when the tab is hidden or closed.
setInterval(saveNow, 3000);
addEventListener("pagehide", saveNow);
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden") saveNow();
});

interface NewTenantInput {
  id: string;
  businessName: string;
  email: string;
  phone: string;
  timezone: string;
  owner: Member;
}

/**
 * Creates an empty, isolated workspace for a newly registered business, on a
 * free trial. Only a few neutral tags are pre-created; every business sets
 * up its own fields, templates and contacts.
 */
export function createTenant(input: NewTenantInput): TenantData {
  const growth = state.platform.plans.find((p) => p.id === "growth");
  const trialDays = growth?.trialDays ?? 14;
  const now = new Date().toISOString();
  const tenant: TenantData = {
    id: input.id,
    createdAt: now,
    members: [input.owner],
    invitations: [],
    accounts: [],
    audit: [{ id: `au-${input.id}`, actor: input.owner.name, action: `created the organization ${input.businessName}`, resource: "settings", at: now }],
    contacts: [],
    // No tags until the business adds its own; untagged contacts show as "Default".
    tags: [],
    customFields: [],
    segments: [],
    templates: [],
    campaigns: [],
    recipients: [],
    usedIdempotencyKeys: [],
    pausedAt: {},
    conversations: [],
    messages: [],
    notes: [],
    workflows: [],
    workflowRuns: [],
    subscription: {
      planId: "growth",
      status: "trial",
      cycle: "monthly",
      currentPeriodEnd: fromNow(trialDays * DAY),
      cancelAtPeriodEnd: false,
      trialEndsAt: fromNow(trialDays * DAY),
    },
    invoices: [],
    storageUsedBytes: 0,
    limitOverrides: {},
    suspendedReason: null,
    business: {
      name: input.businessName,
      logoDataUrl: null,
      email: input.email,
      phone: input.phone,
      address: "",
      timezone: input.timezone,
    },
    profiles: {},
    preferences: {},
    notificationPrefs: {},
    sessions: [{ id: `${input.id}-ss1`, device: "This browser", location: "—", lastActiveAt: now, current: true }],
    notifications: [
      {
        id: `${input.id}-nt1`,
        kind: "system",
        title: "Welcome to Zenvora",
        body: "Start by connecting your WhatsApp Business number, then import contacts and invite your team.",
        at: now,
        link: "/app/whatsapp",
        readBy: [],
      },
    ],
  };
  state.tenants[input.id] = tenant;
  saveNow();
  return tenant;
}

export function defaultPreferences(): Preferences {
  return { timezone: db.business.timezone || BROWSER_TIMEZONE, dateFormat: "DD/MM/YYYY", timeFormat: "12h", language: "en" };
}

export function notificationPrefsFor(memberId: string): NotificationPrefs {
  return db.notificationPrefs[memberId] ?? clone(defaultNotificationPrefs);
}
