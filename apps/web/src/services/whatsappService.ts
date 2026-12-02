import type { Actor } from "../types/team";
import type { SignupResult, WhatsAppAccount, WhatsAppSnapshot } from "../types/whatsapp";
import { api } from "./apiClient";

/**
 * /api/v1/whatsapp-accounts. Meta tokens never reach the frontend.
 *
 * Production connect flow:
 *   1. Frontend launches Meta Embedded Signup (FB.login with the config ID).
 *   2. Meta returns an authorization code, WABA ID and phone number ID.
 *   3. POST /whatsapp-accounts/connect sends those to the backend, which
 *      exchanges the code for a token, stores it encrypted, subscribes the
 *      app to the WABA's webhooks and registers the number.
 * With META_MODE=fake the backend simulates Meta from the names alone.
 */

export { isValidPhone, normalizePhone } from "../utils/phone";

/** Sending accounts from the API, for synchronous pickers. */
let sendingCache: WhatsAppAccount[] | null = null;

type SnapshotWire = Omit<WhatsAppSnapshot, "accountLimit"> & { accountLimit: number | null };

export const whatsappService = {
  async list(_actor: Actor): Promise<WhatsAppSnapshot> {
    const snapshot = await api.get<SnapshotWire>("/whatsapp-accounts");
    sendingCache = snapshot.accounts;
    return { ...snapshot, accountLimit: snapshot.accountLimit ?? Infinity };
  },

  /**
   * Minimal list for pickers in Templates and Campaigns (no secrets). Served
   * from the last server list; call `loadSendingAccounts()` to refresh.
   */
  listSendingAccounts(): WhatsAppAccount[] {
    return structuredClone(sendingCache ?? []);
  },

  async loadSendingAccounts(): Promise<WhatsAppAccount[]> {
    sendingCache = await api.get<WhatsAppAccount[]>("/whatsapp-accounts/sending");
    return sendingCache;
  },

  async connect(_actor: Actor, result: SignupResult & { code?: string; wabaId?: string; phoneNumberId?: string }): Promise<WhatsAppAccount> {
    const account = await api.post<WhatsAppAccount>("/whatsapp-accounts/connect", result);
    await whatsappService.loadSendingAccounts();
    return account;
  },

  async reconnect(_actor: Actor, id: string, code?: string): Promise<WhatsAppAccount> {
    const account = await api.post<WhatsAppAccount>(`/whatsapp-accounts/${encodeURIComponent(id)}/reconnect`, code ? { code } : {});
    await whatsappService.loadSendingAccounts();
    return account;
  },

  async setDefault(_actor: Actor, id: string): Promise<void> {
    await api.post(`/whatsapp-accounts/${encodeURIComponent(id)}/default`);
    await whatsappService.loadSendingAccounts();
  },

  async disconnect(_actor: Actor, id: string): Promise<void> {
    await api.delete(`/whatsapp-accounts/${encodeURIComponent(id)}`);
    await whatsappService.loadSendingAccounts();
  },
};

/** Clears cached server data when the active business changes. */
export function resetWhatsAppCache() {
  sendingCache = null;
}
