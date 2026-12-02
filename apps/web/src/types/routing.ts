export interface Team {
  id: string;
  name: string;
  memberIds: string[];
}

export type RoutingCondition =
  | { kind: "any" }
  | { kind: "keyword"; keywords: string[] }
  | { kind: "tag"; tagId: string }
  | { kind: "field"; key: string; value: string };

export type RoutingTarget =
  | { kind: "team"; teamId: string; strategy: "round_robin" | "least_busy" }
  | { kind: "agent"; memberId: string };

/** Checked top to bottom when a new conversation starts; the first match assigns it. */
export interface RoutingRule {
  id: string;
  name: string;
  enabled: boolean;
  condition: RoutingCondition;
  target: RoutingTarget;
  matched: number;
}

export interface RoutingSettings {
  /** Agents at this many open conversations are skipped. null = no cap. */
  maxOpenPerAgent: number | null;
  /** Where conversations go when no rule matches or every agent is full. */
  fallbackTeamId: string | null;
  /** Round-robin pointer per team. */
  lastAssigned: Record<string, string>;
}

export interface RoutingDecision {
  ruleId: string | null;
  ruleName: string | null;
  memberId: string | null;
  reason: string;
  /** Open conversations per candidate when the decision was made. */
  loads: { memberId: string; name: string; open: number; full: boolean }[];
}
