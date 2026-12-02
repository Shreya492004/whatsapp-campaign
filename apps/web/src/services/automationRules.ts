import type { KeywordMatch } from "../types/automation";
import type { RoutingCondition, RoutingDecision, RoutingRule, RoutingSettings, Team } from "../types/routing";

/**
 * Pure automation rules shared with the API (apps/api/src/rules/automation.rs)
 * through shared/fixtures/automation.json: keyword matching and routing.
 */

/** Edit distance, capped: returns max + 1 as soon as the distance exceeds `max`. */
function distance(a: string, b: string, max: number): number {
  if (Math.abs(a.length - b.length) > max) return max + 1;
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    let best = i;
    for (let j = 1; j <= b.length; j++) {
      row[j] = Math.min(prev[j] + 1, row[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
      best = Math.min(best, row[j]);
    }
    if (best > max) return max + 1;
    prev = row;
  }
  return prev[b.length];
}

const words = (text: string) => text.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);

/** Whether a customer message matches one keyword under the chosen rule. */
export function keywordMatches(message: string, keyword: string, match: KeywordMatch): boolean {
  const text = message.trim().toLowerCase();
  const kw = keyword.trim().toLowerCase();
  if (!text || !kw) return false;
  if (match === "exact") return text.replace(/[.!?\s]+$/, "") === kw;
  if (match === "contains") return text.includes(kw);
  // Fuzzy: every word of the keyword appears in the message, allowing typos (1 for 4–7 letters, 2 for longer words).
  const msgWords = words(text);
  return words(kw).every((k) => {
    const allowed = k.length >= 8 ? 2 : k.length >= 4 ? 1 : 0;
    return msgWords.some((w) => distance(w, k, allowed) <= allowed);
  });
}

export interface RouteContact {
  tagIds: string[];
  fields: Record<string, string>;
}

export function conditionMatches(condition: RoutingCondition, contact: RouteContact, message: string): boolean {
  switch (condition.kind) {
    case "any":
      return true;
    case "keyword": {
      const text = message.toLowerCase();
      return condition.keywords.some((k) => k && text.includes(k.toLowerCase()));
    }
    case "tag":
      return contact.tagIds.includes(condition.tagId);
    case "field":
      return (contact.fields[condition.key] ?? "").trim().toLowerCase() === condition.value.trim().toLowerCase();
  }
}

/** Picks a member of a team, skipping inactive and full agents. */
function pickFromTeam(teams: Team[], teamId: string, strategy: "round_robin" | "least_busy", settings: RoutingSettings, loads: RoutingDecision["loads"]): string | null {
  const team = teams.find((t) => t.id === teamId);
  if (!team) return null;
  const free = team.memberIds.filter((id) => loads.some((l) => l.memberId === id && !l.full));
  if (free.length === 0) return null;
  if (strategy === "least_busy") {
    return [...free].sort((a, b) => loads.find((l) => l.memberId === a)!.open - loads.find((l) => l.memberId === b)!.open || team.memberIds.indexOf(a) - team.memberIds.indexOf(b))[0];
  }
  // Round robin: the next free member after the last one assigned, in team order.
  const last = team.memberIds.indexOf(settings.lastAssigned[teamId] ?? "");
  for (let step = 1; step <= team.memberIds.length; step++) {
    const id = team.memberIds[(last + step) % team.memberIds.length];
    if (free.includes(id)) return id;
  }
  return null;
}

export interface RouteInput {
  rules: RoutingRule[];
  settings: RoutingSettings;
  teams: Team[];
  /** Routable members (active owners, admins, agents) with their open conversations. */
  members: { id: string; name: string; open: number }[];
  contact: RouteContact;
  message: string;
}

/**
 * Decides who should get a new conversation. Returns the decision and, when a
 * team was used, the team id whose round-robin pointer should move.
 */
export function decideRoute(input: RouteInput): { decision: RoutingDecision; teamId: string | null } {
  const { rules, settings, teams, contact, message } = input;
  const loads = input.members.map((m) => ({ memberId: m.id, name: m.name, open: m.open, full: settings.maxOpenPerAgent !== null && m.open >= settings.maxOpenPerAgent }));
  const done = (decision: Omit<RoutingDecision, "loads">, teamId: string | null = null) => ({ decision: { ...decision, loads }, teamId: decision.memberId ? teamId : null });

  let skipped = "";
  for (const rule of rules) {
    if (!rule.enabled || !conditionMatches(rule.condition, contact, message)) continue;
    if (rule.target.kind === "agent") {
      const target = rule.target;
      const load = loads.find((l) => l.memberId === target.memberId);
      if (load && !load.full) return done({ ruleId: rule.id, ruleName: rule.name, memberId: load.memberId, reason: `Matched "${rule.name}".` });
      skipped = `"${rule.name}" matched, but ${load ? `${load.name} is at the limit` : "that agent is inactive"}.`;
      break;
    }
    const memberId = pickFromTeam(teams, rule.target.teamId, rule.target.strategy, settings, loads);
    if (memberId) return done({ ruleId: rule.id, ruleName: rule.name, memberId, reason: `Matched "${rule.name}" (${rule.target.strategy === "round_robin" ? "next in turn" : "fewest open chats"}).` }, rule.target.teamId);
    skipped = `"${rule.name}" matched, but everyone in that team is inactive or at the limit.`;
    break;
  }
  if (settings.fallbackTeamId) {
    const memberId = pickFromTeam(teams, settings.fallbackTeamId, "least_busy", settings, loads);
    const team = teams.find((t) => t.id === settings.fallbackTeamId)?.name ?? "fallback team";
    if (memberId) return done({ ruleId: null, ruleName: null, memberId, reason: `${skipped || "No rule matched."} Sent to the ${team} team (fewest open chats).` });
    return done({ ruleId: null, ruleName: null, memberId: null, reason: `${skipped || "No rule matched."} The ${team} team is full too, so it stays unassigned.` });
  }
  return done({ ruleId: null, ruleName: null, memberId: null, reason: `${skipped || "No rule matched."} No fallback team is set, so it stays unassigned.` });
}
