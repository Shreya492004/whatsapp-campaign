import type { BusinessProfile, NotificationPrefs, PersonalProfile, Preferences, UserSession } from "../types/settings";
import type { Actor, AuditEntry } from "../types/team";
import { isValidEmail } from "../utils/format";
import { GB } from "./billingService";
import { currentPlan, delay, listAudit, recordAudit, requirePermission } from "./serviceUtils";
import { db, defaultPreferences, notificationPrefsFor } from "./store";

/** Stand-in for /api/v1/settings, /storage (logo/photo uploads) and /audit-logs. */

export const MAX_IMAGE_BYTES = 1024 * 1024;
export const IMAGE_TYPES = ["image/png", "image/jpeg", "image/webp"];

function checkImage(dataUrl: string | null, previous: string | null) {
  if (!dataUrl || dataUrl === previous) return;
  const bytes = Math.round((dataUrl.length * 3) / 4);
  if (bytes > MAX_IMAGE_BYTES) throw new Error("Images must be 1 MB or smaller.");
  const limit = currentPlan().limits.storageGb;
  if (limit !== null && (db.storageUsedBytes + bytes) / GB > limit) throw new Error("Not enough storage left on your plan.");
  db.storageUsedBytes += bytes;
}

export const settingsService = {
  async business(actor: Actor): Promise<BusinessProfile> {
    await delay();
    requirePermission(actor, "settings:business");
    return structuredClone(db.business);
  },

  async saveBusiness(actor: Actor, profile: BusinessProfile): Promise<void> {
    await delay();
    requirePermission(actor, "settings:business");
    if (!profile.name.trim()) throw new Error("Organization name is required.");
    if (profile.email && !isValidEmail(profile.email)) throw new Error("Enter a valid business email.");
    checkImage(profile.logoDataUrl, db.business.logoDataUrl);
    db.business = { ...profile, name: profile.name.trim() };
    recordAudit(actor, "settings", "updated the business profile");
  },

  async profile(actor: Actor): Promise<PersonalProfile> {
    await delay();
    const member = db.members.find((m) => m.id === actor.id);
    return structuredClone(db.profiles[actor.id] ?? { name: member?.name ?? actor.name, email: member?.email ?? "", photoDataUrl: null });
  },

  async saveProfile(actor: Actor, profile: PersonalProfile): Promise<void> {
    await delay();
    if (!profile.name.trim()) throw new Error("Name is required.");
    checkImage(profile.photoDataUrl, db.profiles[actor.id]?.photoDataUrl ?? null);
    db.profiles[actor.id] = { ...profile, name: profile.name.trim() };
    db.members = db.members.map((m) => (m.id === actor.id ? { ...m, name: profile.name.trim() } : m));
  },

  /** DEMO: no password is stored. The API must verify the current password and hash the new one. */
  async changePassword(_actor: Actor, current: string, next: string): Promise<void> {
    await delay(400);
    if (!current) throw new Error("Enter your current password.");
    if (next.length < 10) throw new Error("Use at least 10 characters for the new password.");
    if (next === current) throw new Error("The new password must be different.");
  },

  async preferences(actor: Actor): Promise<Preferences> {
    await delay();
    return structuredClone(db.preferences[actor.id] ?? defaultPreferences());
  },

  async savePreferences(actor: Actor, prefs: Preferences): Promise<void> {
    await delay();
    db.preferences[actor.id] = prefs;
  },

  async sessions(): Promise<UserSession[]> {
    await delay();
    return structuredClone(db.sessions);
  },

  async revokeSession(actor: Actor, id: string | "others"): Promise<void> {
    await delay();
    db.sessions = db.sessions.filter((s) => s.current || (id !== "others" && s.id !== id));
    recordAudit(actor, "settings", id === "others" ? "signed out all other sessions" : "signed out a session");
  },

  async notificationPrefs(actor: Actor): Promise<NotificationPrefs> {
    await delay();
    return notificationPrefsFor(actor.id);
  },

  async saveNotificationPrefs(actor: Actor, prefs: NotificationPrefs): Promise<void> {
    await delay();
    db.notificationPrefs[actor.id] = prefs;
  },

  async activity(actor: Actor): Promise<AuditEntry[]> {
    await delay();
    requirePermission(actor, "settings:audit");
    return listAudit();
  },

};
