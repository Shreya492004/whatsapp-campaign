import { WORKFLOW_TYPES } from "../config/automation";
import type { Workflow, WorkflowRun, WorkflowType } from "../types/automation";
import type { Actor } from "../types/team";
import { currentPlan, delay, newId, now, recordAudit, requirePermission, requireQuota } from "./serviceUtils";
import { db } from "./store";

/**
 * Stand-in for /api/v1/automation. Execution in production runs on the queue
 * with loop prevention (one auto-reply per contact per rule per 24h), rate
 * limits, consent checks and Meta's 24-hour window rules.
 */

export interface AutomationSnapshot {
  workflows: Workflow[];
  runs: WorkflowRun[];
  limit: number | null;
  planName: string;
}

function validate(type: WorkflowType, name: string, config: Record<string, string>) {
  if (!name.trim()) throw new Error("Give the workflow a name.");
  for (const field of WORKFLOW_TYPES[type].fields) {
    if (field.required && !config[field.key]?.trim()) throw new Error(`${field.label} is required.`);
  }
  if (type === "assign" && config.strategy === "specific" && !config.agentId) throw new Error("Choose the agent.");
  if (type === "business_hours" && config.start >= config.end) throw new Error("Closing time must be after opening time.");
}

export const automationService = {
  async list(actor: Actor): Promise<AutomationSnapshot> {
    await delay();
    requirePermission(actor, "automation:view");
    return {
      workflows: structuredClone(db.workflows),
      runs: structuredClone(db.workflowRuns),
      limit: currentPlan().limits.workflows,
      planName: currentPlan().name,
    };
  },

  async save(actor: Actor, input: { name: string; type: WorkflowType; config: Record<string, string> }, id?: string): Promise<void> {
    await delay();
    requirePermission(actor, "automation:manage");
    validate(input.type, input.name, input.config);
    if (id) {
      db.workflows = db.workflows.map((w) => (w.id === id ? { ...w, ...input, name: input.name.trim(), updatedAt: now() } : w));
    } else {
      requireQuota(db.workflows.length, currentPlan().limits.workflows, "automation workflows");
      db.workflows = [
        ...db.workflows,
        { id: newId("wf"), ...input, name: input.name.trim(), enabled: true, createdAt: now(), updatedAt: now(), runs: 0, lastRunAt: null },
      ];
    }
    recordAudit(actor, "automation", `${id ? "updated" : "created"} workflow "${input.name.trim()}"`);
  },

  async toggle(actor: Actor, id: string, enabled: boolean): Promise<void> {
    await delay(150);
    requirePermission(actor, "automation:manage");
    const wf = db.workflows.find((w) => w.id === id);
    if (!wf) throw new Error("Workflow not found.");
    // Only one welcome / business-hours rule may be active at a time, to prevent double replies.
    if (enabled && (wf.type === "welcome" || wf.type === "business_hours")) {
      const clash = db.workflows.find((w) => w.id !== id && w.enabled && w.type === wf.type);
      if (clash) throw new Error(`Turn off "${clash.name}" first. Only one ${WORKFLOW_TYPES[wf.type].label.toLowerCase()} can be active.`);
    }
    db.workflows = db.workflows.map((w) => (w.id === id ? { ...w, enabled, updatedAt: now() } : w));
    recordAudit(actor, "automation", `${enabled ? "turned on" : "turned off"} workflow "${wf.name}"`);
  },

  async remove(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "automation:manage");
    const wf = db.workflows.find((w) => w.id === id);
    db.workflows = db.workflows.filter((w) => w.id !== id);
    recordAudit(actor, "automation", `deleted workflow "${wf?.name ?? id}"`);
  },

  activeCount(): number {
    return db.workflows.filter((w) => w.enabled).length;
  },
};
