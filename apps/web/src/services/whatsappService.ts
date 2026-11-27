import type { Actor } from "../types/team";
import type { SignupResult, WhatsAppAccount, WhatsAppSnapshot } from "../types/whatsapp";
import { currentPlan, delay, listAudit, newId, now, recordAudit, requirePermission, requireQuota } from "./serviceUtils";
import { db, platform } from "./store";

/**
 * Stand-in for /api/v1/whatsapp-accounts. Meta tokens never reach the
 * frontend in either version.
 *
 * Production connect flow:
 *   1. Frontend launches Meta Embedded Signup (FB.login with the config ID).
 *   2. Meta returns an authorization code, WABA ID and phone number ID.
 *   3. POST /whatsapp-accounts/connect sends those to the backend, which
 *      exchanges the code for a token, stores it encrypted, subscribes the
 *      app to the WABA's webhooks and registers the number.
 */

const randomDigits = (length: number) => Array.from({ length }, () => Math.floor(Math.random() * 10)).join("");

/** Digits only, with a leading + — used to compare numbers. */
export function normalizePhone(value: string): string {
  const trimmed = value.trim();
  return (trimmed.startsWith("+") ? "+" : "") + trimmed.replace(/\D/g, "");
}

export function isValidPhone(value: string): boolean {
  return /^\+[1-9]\d{7,14}$/.test(normalizePhone(value));
}

function findAccount(id: string): WhatsAppAccount {
  const account = db.accounts.find((a) => a.id === id);
  if (!account) throw new Error("This account is no longer connected.");
  return account;
}

export const whatsappService = {
  async list(actor: Actor): Promise<WhatsAppSnapshot> {
    await delay();
    requirePermission(actor, "whatsapp:view");
    const plan = currentPlan();
    return {
      accounts: structuredClone(db.accounts),
      audit: listAudit("whatsapp"),
      accountLimit: plan.limits.whatsappAccounts ?? Infinity,
      planName: plan.name,
    };
  },

  /** Minimal list for pickers in Templates and Campaigns (no secrets). */
  listSendingAccounts(): WhatsAppAccount[] {
    return structuredClone(db.accounts);
  },

  async connect(actor: Actor, result: SignupResult): Promise<WhatsAppAccount> {
    await delay(400);
    requirePermission(actor, "whatsapp:connect");
    requireQuota(db.accounts.length, currentPlan().limits.whatsappAccounts, "WhatsApp accounts");
    if (!isValidPhone(result.phoneNumber)) throw new Error("Meta returned an invalid phone number.");
    const phone = normalizePhone(result.phoneNumber);
    if (db.accounts.some((a) => normalizePhone(a.phoneNumber) === phone)) {
      throw new Error("This phone number is already connected to this organization.");
    }
    const account: WhatsAppAccount = {
      id: newId("w"),
      businessName: result.businessName.trim(),
      displayName: result.displayName.trim(),
      phoneNumber: result.phoneNumber.trim(),
      wabaId: `1048${randomDigits(11)}`,
      phoneNumberId: `1092${randomDigits(11)}`,
      status: "connected",
      // New portfolios start unverified with Meta's entry-level messaging limit.
      verification: "unverified",
      quality: "unknown",
      messagingLimit: "250 business-initiated / 24h",
      isDefault: !db.accounts.some((a) => a.isDefault),
      connectedAt: now(),
      connectedBy: actor.name,
      lastWebhookAt: now(),
      error: null,
    };
    db.accounts = [...db.accounts, account];
    recordAudit(actor, "whatsapp", `connected ${account.displayName} (${account.phoneNumber})`);
    return structuredClone(account);
  },

  async reconnect(actor: Actor, id: string): Promise<WhatsAppAccount> {
    await delay(400);
    requirePermission(actor, "whatsapp:connect");
    const account = findAccount(id);
    const updated: WhatsAppAccount = { ...account, status: "connected", error: null, lastWebhookAt: now() };
    db.accounts = db.accounts.map((a) => (a.id === id ? updated : a));
    platform.incidents = platform.incidents.map((i) => (i.message.includes(account.displayName) ? { ...i, resolved: true } : i));
    recordAudit(actor, "whatsapp", `reconnected ${account.displayName}`);
    return structuredClone(updated);
  },

  async setDefault(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "whatsapp:connect");
    const account = findAccount(id);
    if (account.status !== "connected") throw new Error("Only a working connected account can be the default sender.");
    db.accounts = db.accounts.map((a) => ({ ...a, isDefault: a.id === id }));
    recordAudit(actor, "whatsapp", `made ${account.displayName} the default sending account`);
  },

  async disconnect(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "whatsapp:disconnect");
    const account = findAccount(id);
    db.accounts = db.accounts.filter((a) => a.id !== id);
    if (account.isDefault) {
      const next = db.accounts.find((a) => a.status === "connected");
      if (next) db.accounts = db.accounts.map((a) => ({ ...a, isDefault: a.id === next.id }));
    }
    recordAudit(actor, "whatsapp", `disconnected ${account.displayName} (${account.phoneNumber})`);
  },
};
