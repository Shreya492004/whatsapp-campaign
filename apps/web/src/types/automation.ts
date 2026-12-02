export type WorkflowType =
  | "welcome"
  | "keyword"
  | "business_hours"
  | "assign"
  | "follow_up"
  | "agent_notify";

export interface Workflow {
  id: string;
  name: string;
  type: WorkflowType;
  enabled: boolean;
  /** Type-specific settings; the shape is described by WORKFLOW_TYPES. */
  config: Record<string, string>;
  createdAt: string;
  updatedAt: string;
  runs: number;
  lastRunAt: string | null;
}

export type RunResult = "success" | "skipped" | "failed";

export interface WorkflowRun {
  id: string;
  workflowId: string;
  workflowName: string;
  at: string;
  contactName: string;
  result: RunResult;
  detail: string;
}

export type KeywordMatch = "exact" | "contains" | "fuzzy";

/** Instant reply when an incoming message matches keywords (checked in list order). */
export interface KeywordAction {
  id: string;
  keywords: string[];
  match: KeywordMatch;
  /** Reply text, used when no saved reply is chosen. */
  reply: string;
  savedReplyId: string | null;
  /** When set, the keyword starts this chatbot instead of sending a reply. */
  chatbotId?: string | null;
  /** Also record a marketing opt-out for the contact who sent it. */
  optOut?: boolean;
  enabled: boolean;
  triggered: number;
  updatedAt: string;
}

/** Fallback reply sent when no rule or keyword matched and no agent answered in time. */
export interface DefaultAction {
  enabled: boolean;
  message: string;
  /** Minutes to wait for an agent reply before the fallback is sent. */
  waitMinutes: number;
  /** Send at most once per conversation every 24 hours. */
  oncePerDay: boolean;
}
