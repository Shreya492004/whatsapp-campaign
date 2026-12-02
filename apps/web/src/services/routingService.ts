import type { Contact, CustomField, Tag } from "../types/contacts";
import type { RoutingCondition, RoutingDecision, RoutingRule, RoutingSettings, RoutingTarget, Team } from "../types/routing";
import type { Actor, Member } from "../types/team";
import { api } from "./apiClient";
import { decideRoute } from "./automationRules";
import { contactsService } from "./contactsService";

/**
 * /api/v1/routing. The server routes every new conversation with these rules
 * (rules/automation.rs); the tester runs the same shared rule locally on the
 * last snapshot.
 */

export interface RoutingSnapshot {
  teams: Team[];
  rules: RoutingRule[];
  settings: RoutingSettings;
  /** Members who can take conversations. */
  agents: Member[];
  /** Open conversations per member right now. */
  loads: Record<string, number>;
  unassignedOpen: number;
}

export type RuleInput = Pick<RoutingRule, "name" | "condition" | "target">;

export { conditionMatches } from "./automationRules";

let cache: RoutingSnapshot | null = null;

export function describeCondition(c: RoutingCondition): string {
  switch (c.kind) {
    case "any":
      return "Any new conversation";
    case "keyword":
      return `Message mentions ${c.keywords.map((k) => `"${k}"`).join(" or ")}`;
    case "tag":
      return `Contact has tag "${tagNames.get(c.tagId) ?? "deleted tag"}"`;
    case "field":
      return `${fieldLabels.get(c.key) ?? c.key} is "${c.value}"`;
  }
}

export function describeTarget(t: RoutingTarget): string {
  if (t.kind === "agent") return `Always ${cache?.agents.find((m) => m.id === t.memberId)?.name ?? "a removed member"}`;
  const team = cache?.teams.find((x) => x.id === t.teamId)?.name ?? "deleted team";
  return `Team ${team} · ${t.strategy === "round_robin" ? "round robin" : "least busy first"}`;
}

/** Tags, fields and contacts for the rule form and tester, from the routing page's own load. */
let lookups: { tags: Tag[]; fields: CustomField[]; contacts: Contact[] } = { tags: [], fields: [], contacts: [] };
let tagNames = new Map<string, string>();
let fieldLabels = new Map<string, string>();

export function routingLookups() {
  return lookups;
}

const id = (x: string) => encodeURIComponent(x);

export const routingService = {
  async snapshot(_actor: Actor): Promise<RoutingSnapshot> {
    const [snap, contacts] = await Promise.all([api.get<RoutingSnapshot>("/routing"), contactsService.list(_actor).catch(() => null)]);
    if (contacts) {
      lookups = { tags: contacts.tags, fields: contacts.customFields, contacts: contacts.contacts };
      tagNames = new Map(contacts.tags.map((t) => [t.id, t.name]));
      fieldLabels = new Map(contacts.customFields.map((f) => [f.key, f.label]));
    }
    cache = snap;
    return structuredClone(snap);
  },

  async saveTeam(_actor: Actor, input: { name: string; memberIds: string[] }, teamId?: string): Promise<void> {
    if (teamId) await api.put(`/routing/teams/${id(teamId)}`, input);
    else await api.post("/routing/teams", input);
  },

  async removeTeam(_actor: Actor, teamId: string): Promise<void> {
    await api.delete(`/routing/teams/${id(teamId)}`);
  },

  async saveRule(_actor: Actor, input: RuleInput, ruleId?: string): Promise<void> {
    if (ruleId) await api.put(`/routing/rules/${id(ruleId)}`, input);
    else await api.post("/routing/rules", input);
  },

  async toggleRule(_actor: Actor, ruleId: string, enabled: boolean): Promise<void> {
    await api.post(`/routing/rules/${id(ruleId)}/enabled`, { enabled });
  },

  async moveRule(_actor: Actor, ruleId: string, direction: -1 | 1): Promise<void> {
    await api.post(`/routing/rules/${id(ruleId)}/move`, { direction });
  },

  async removeRule(_actor: Actor, ruleId: string): Promise<void> {
    await api.delete(`/routing/rules/${id(ruleId)}`);
  },

  async saveSettings(_actor: Actor, input: Pick<RoutingSettings, "maxOpenPerAgent" | "fallbackTeamId">): Promise<void> {
    await api.put("/routing/settings", input);
  },

  /** Dry run for the tester: who would get a conversation from this contact and message. */
  preview(contactId: string, message: string): RoutingDecision {
    const contact = lookups.contacts.find((c) => c.id === contactId);
    if (!contact) throw new Error("Choose a contact.");
    if (!cache) throw new Error("Routing settings are still loading.");
    const members = cache.agents.map((m) => ({ id: m.id, name: m.name, open: cache!.loads[m.id] ?? 0 }));
    return decideRoute({ rules: cache.rules, settings: cache.settings, teams: cache.teams, members, contact, message }).decision;
  },

  /** Routes every open, unassigned conversation now, using each one's latest customer message. */
  async routeUnassigned(_actor: Actor): Promise<{ assigned: number; left: number }> {
    return api.post<{ assigned: number; left: number }>("/routing/route-unassigned");
  },
};
