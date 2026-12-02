import type { LibraryTemplate } from "../config/templateLibrary";
import type { MessageTemplate, TemplateInput } from "../types/templates";
import type { Actor } from "../types/team";
import { api } from "./apiClient";

/** /api/v1/templates, Meta submission (queued on the server) and status sync. */

export { BODY_LIMIT, FOOTER_LIMIT, HEADER_LIMIT, placeholdersIn, validateTemplate } from "./templateRules";

/** Approved templates from the API, for synchronous pickers (inbox, sequences). */
let approvedCache: MessageTemplate[] | null = null;

const enc = encodeURIComponent;

export const templatesService = {
  async list(_actor: Actor): Promise<MessageTemplate[]> {
    return api.get<MessageTemplate[]>("/templates");
  },

  async get(_actor: Actor, id: string): Promise<MessageTemplate> {
    return api.get<MessageTemplate>(`/templates/${enc(id)}`);
  },

  /**
   * Approved templates that can be sent to customers from campaigns and the
   * inbox. Authentication templates are excluded: they're sent by your own
   * systems when someone requests a code. Served from the last server list;
   * `loadApproved()` refreshes it.
   */
  listApproved(): MessageTemplate[] {
    const list = approvedCache ?? [];
    return structuredClone(list);
  },

  async loadApproved(): Promise<MessageTemplate[]> {
    approvedCache = await api.get<MessageTemplate[]>("/templates/approved");
    return approvedCache;
  },

  async saveDraft(_actor: Actor, input: TemplateInput, id?: string): Promise<MessageTemplate> {
    return id ? api.put<MessageTemplate>(`/templates/${enc(id)}`, input) : api.post<MessageTemplate>("/templates", input);
  },

  async submit(_actor: Actor, input: TemplateInput, id?: string): Promise<MessageTemplate> {
    return api.post<MessageTemplate>(id ? `/templates/${enc(id)}/submit` : "/templates/submit", input);
  },

  async duplicate(_actor: Actor, id: string): Promise<MessageTemplate> {
    return api.post<MessageTemplate>(`/templates/${enc(id)}/duplicate`);
  },

  /**
   * Copies a general library starter as a draft. The server creates any custom
   * field its variables need (e.g. "Reference number").
   */
  async copyFromLibrary(_actor: Actor, starter: LibraryTemplate): Promise<MessageTemplate> {
    return api.post<MessageTemplate>("/templates/from-library", starter);
  },

  async remove(_actor: Actor, id: string): Promise<void> {
    await api.delete(`/templates/${enc(id)}`);
  },

  /** Asks Meta about every pending template; returns how many changed. */
  async syncStatus(_actor: Actor): Promise<number> {
    const { changed } = await api.post<{ changed: number }>("/templates/sync");
    await templatesService.loadApproved().catch(() => undefined);
    return changed;
  },
};

export function resetTemplatesCache() {
  approvedCache = null;
}
