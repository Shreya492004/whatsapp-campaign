import type { Chatbot } from "../types/chatbot";
import type { Actor } from "../types/team";
import { api } from "./apiClient";
import type { BotContext } from "./chatbotEngine";
import { contactsService } from "./contactsService";

/** /api/v1/chatbots. The server validates live bots with the same engine rules. */

export type ChatbotDraft = Pick<Chatbot, "name" | "description" | "trigger" | "blocks" | "connections">;

/** The last list and editor context from the API, for synchronous pickers. */
let listCache: { id: string; name: string; enabled: boolean }[] = [];
let contextCache: BotContext = { fields: [], tags: [], teams: [], members: [] };

function remember(bots: Chatbot[]) {
  listCache = bots.map((b) => ({ id: b.id, name: b.name, enabled: b.enabled }));
}

/** Tags, fields, teams and agents for the editor and its test chat (call `loadContext` first). */
export function botContext(): BotContext {
  return structuredClone(contextCache);
}

const id = (x: string) => encodeURIComponent(x);

export const chatbotService = {
  async list(_actor: Actor): Promise<Chatbot[]> {
    const bots = await api.get<Chatbot[]>("/chatbots");
    remember(bots);
    return bots;
  },

  /** Fills the caches behind `listNow` and `botContext`. */
  async loadContext(actor: Actor): Promise<void> {
    const [, ctx] = await Promise.all([chatbotService.list(actor), api.get<BotContext>("/chatbots/context")]);
    contextCache = ctx;
  },

  /** Synchronous list for pickers in other forms. */
  listNow(): { id: string; name: string; enabled: boolean }[] {
    return structuredClone(listCache);
  },

  async get(actor: Actor, botId: string): Promise<Chatbot> {
    // Contacts load too, for the test chat's "chat as" picker.
    const [bot, ctx] = await Promise.all([
      api.get<Chatbot>(`/chatbots/${id(botId)}`),
      api.get<BotContext>("/chatbots/context"),
      contactsService.list(actor).catch(() => null),
    ]);
    contextCache = ctx;
    return bot;
  },

  async create(_actor: Actor, name: string): Promise<Chatbot> {
    return api.post<Chatbot>("/chatbots", { name });
  },

  async duplicate(_actor: Actor, botId: string): Promise<Chatbot> {
    return api.post<Chatbot>(`/chatbots/${id(botId)}/duplicate`);
  },

  /** Saves the graph. An enabled bot must stay valid; otherwise errors are allowed while drafting. */
  async save(_actor: Actor, botId: string, draft: ChatbotDraft): Promise<Chatbot> {
    return api.put<Chatbot>(`/chatbots/${id(botId)}`, draft);
  },

  async setEnabled(_actor: Actor, botId: string, enabled: boolean): Promise<void> {
    await api.post(`/chatbots/${id(botId)}/enabled`, { enabled });
  },

  async remove(_actor: Actor, botId: string): Promise<void> {
    await api.delete(`/chatbots/${id(botId)}`);
  },
};
