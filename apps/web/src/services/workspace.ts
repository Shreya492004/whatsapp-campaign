import { seedPlans } from "../config/plans";
import type { PlanDefinition, SubscriptionStatus } from "../types/billing";
import type { CustomField, Segment, Tag } from "../types/contacts";
import type { Role } from "../types/roles";
import type { MemberStatus } from "../types/team";
import { api } from "./apiClient";

/**
 * GET /api/v1/workspace: the active business's labels and status, kept in
 * memory for synchronous readers (names of tags, lists, numbers, templates
 * and members; the plan and subscription for banners and limits). Loaded by
 * the admin layout and refreshed after changes that affect it.
 */

export interface Workspace {
  businessName: string;
  subscription: { planId: string; status: SubscriptionStatus; trialEndsAt: string | null; currentPeriodEnd: string };
  plan: PlanDefinition;
  tags: Tag[];
  customFields: CustomField[];
  segments: Segment[];
  accounts: { id: string; displayName: string; status: string }[];
  templates: { id: string; name: string; status: string }[];
  members: { id: string; name: string; role: Role; status: MemberStatus }[];
}

const plans = seedPlans;

function empty(): Workspace {
  return {
    businessName: "",
    subscription: { planId: "growth", status: "active", trialEndsAt: null, currentPeriodEnd: new Date().toISOString() },
    plan: plans.find((p) => p.id === "growth") ?? plans[0],
    tags: [],
    customFields: [],
    segments: [],
    accounts: [],
    templates: [],
    members: [],
  };
}

let cache: Workspace = empty();
const listeners = new Set<() => void>();

export function workspace(): Workspace {
  return cache;
}

export async function loadWorkspace(): Promise<Workspace> {
  cache = await api.get<Workspace>("/workspace");
  listeners.forEach((l) => l());
  return cache;
}

export function clearWorkspace() {
  cache = empty();
}

/** Re-render hook support: called after each load. */
export function onWorkspaceChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The plans offered publicly (pricing page), from shared/plans.json. */
export function publicPlans(): PlanDefinition[] {
  return plans.filter((p) => !p.archived).sort((a, b) => a.displayOrder - b.displayOrder);
}
