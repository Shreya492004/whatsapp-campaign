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
