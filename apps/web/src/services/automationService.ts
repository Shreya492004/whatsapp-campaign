import type { DefaultAction, KeywordAction, KeywordMatch, Workflow, WorkflowRun, WorkflowType } from "../types/automation";
import type { SavedReply } from "../types/replies";
import type { Actor } from "../types/team";
import { api } from "./apiClient";
import { keywordMatches } from "./automationRules";
import { chatbotService } from "./chatbotService";

/**
 * /api/v1/automation. The server runs these rules on every incoming message
 * (keyword actions, workflows, default action) with loop prevention, consent
 * checks and Meta's 24-hour window.
 */

export { keywordMatches };

export interface AutomationSnapshot {
  workflows: Workflow[];
  runs: WorkflowRun[];
  limit: number | null;
  planName: string;
  keywordActions: KeywordAction[];
  defaultAction: DefaultAction;
  savedReplies: SavedReply[];
}

export interface KeywordActionInput {
  keywords: string[];
  match: KeywordMatch;
  reply: string;
  savedReplyId: string | null;
  /** Start this chatbot instead of replying. */
  chatbotId: string | null;
  optOut: boolean;
}

/** The last snapshot, for the keyword tester and `activeCount`. */
let cache: AutomationSnapshot | null = null;

/** The first enabled keyword action (in list order) that matches, with its reply text. */
export function findKeywordAction(message: string): { action: KeywordAction; keyword: string; reply: string; chatbotName: string | null } | null {
  for (const action of cache?.keywordActions ?? []) {
    if (!action.enabled) continue;
    const keyword = action.keywords.find((k) => keywordMatches(message, k, action.match));
    if (!keyword) continue;
    const saved = action.savedReplyId ? cache?.savedReplies.find((r) => r.id === action.savedReplyId) : null;
    const bot = action.chatbotId ? chatbotService.listNow().find((b) => b.id === action.chatbotId) : null;
    return { action: structuredClone(action), keyword, reply: saved?.text ?? action.reply, chatbotName: bot?.name ?? null };
  }
  return null;
}

const id = (x: string) => encodeURIComponent(x);

export const automationService = {
  async list(_actor: Actor): Promise<AutomationSnapshot> {
    cache = await api.get<AutomationSnapshot>("/automation");
    return structuredClone(cache);
  },

  async save(_actor: Actor, input: { name: string; type: WorkflowType; config: Record<string, string> }, workflowId?: string): Promise<void> {
    if (workflowId) await api.put(`/automation/workflows/${id(workflowId)}`, input);
    else await api.post("/automation/workflows", input);
  },

  async toggle(_actor: Actor, workflowId: string, enabled: boolean): Promise<void> {
    await api.post(`/automation/workflows/${id(workflowId)}/enabled`, { enabled });
  },

  async remove(_actor: Actor, workflowId: string): Promise<void> {
    await api.delete(`/automation/workflows/${id(workflowId)}`);
  },

  /** Saves a new rule order; rules are checked top to bottom and the first match wins. */
  async reorder(_actor: Actor, ids: string[]): Promise<void> {
    await api.put("/automation/workflows/order", { ids });
  },

  async saveKeywordAction(_actor: Actor, input: KeywordActionInput, actionId?: string): Promise<void> {
    if (actionId) await api.put(`/automation/keyword-actions/${id(actionId)}`, input);
    else await api.post("/automation/keyword-actions", input);
  },

  async toggleKeywordAction(_actor: Actor, actionId: string, enabled: boolean): Promise<void> {
    await api.post(`/automation/keyword-actions/${id(actionId)}/enabled`, { enabled });
  },

  async removeKeywordAction(_actor: Actor, actionId: string): Promise<void> {
    await api.delete(`/automation/keyword-actions/${id(actionId)}`);
  },

  async saveDefaultAction(_actor: Actor, input: DefaultAction): Promise<void> {
    await api.put("/automation/default-action", input);
  },

  activeCount(): number {
    return cache?.workflows.filter((w) => w.enabled).length ?? 0;
  },
};
