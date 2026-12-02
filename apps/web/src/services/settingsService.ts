import type { BusinessProfile, NotificationPrefs, PersonalProfile, Preferences, UserSession } from "../types/settings";
import type { Actor, AuditEntry } from "../types/team";
import { api } from "./apiClient";
import { loadWorkspace } from "./workspace";

/**
 * /api/v1/settings, /uploads (logo and photo), /sessions, /auth/change-password
 * and /audit-logs. Images are uploaded first and checked by the server (type
 * from the content, 1 MB, plan storage); the profile then points at the file.
 */

export const MAX_IMAGE_BYTES = 1024 * 1024;
export const IMAGE_TYPES = ["image/png", "image/jpeg", "image/webp"];

/**
 * The file id to save for an image field: a new upload for a picked image
 * (a data: URL), null when cleared, undefined when unchanged.
 */
async function imageField(value: string | null, previous: string | null, purpose: "logo" | "photo"): Promise<string | null | undefined> {
  if (value === previous) return undefined;
  if (value === null) return null;
  if (!value.startsWith("data:")) return undefined;
  const blob = await (await fetch(value)).blob();
  if (blob.size > MAX_IMAGE_BYTES) throw new Error("Images must be 1 MB or smaller.");
  const uploaded = await api.upload<{ id: string }>(`/uploads?purpose=${purpose}`, blob);
  return uploaded.id;
}

let lastBusiness: BusinessProfile | null = null;
let lastProfile: PersonalProfile | null = null;

export const settingsService = {
  async business(_actor: Actor): Promise<BusinessProfile> {
    lastBusiness = await api.get<BusinessProfile>("/settings/business");
    return structuredClone(lastBusiness);
  },

  async saveBusiness(_actor: Actor, profile: BusinessProfile): Promise<void> {
    const logoFileId = await imageField(profile.logoDataUrl, lastBusiness?.logoDataUrl ?? null, "logo");
    const { logoDataUrl: _logo, ...rest } = profile;
    await api.put("/settings/business", logoFileId === undefined ? rest : { ...rest, logoFileId });
    await loadWorkspace().catch(() => undefined);
  },

  async profile(_actor: Actor): Promise<PersonalProfile> {
    lastProfile = await api.get<PersonalProfile>("/settings/profile");
    return structuredClone(lastProfile);
  },

  async saveProfile(_actor: Actor, profile: PersonalProfile): Promise<void> {
    const photoFileId = await imageField(profile.photoDataUrl, lastProfile?.photoDataUrl ?? null, "photo");
    const { photoDataUrl: _photo, ...rest } = profile;
    await api.put("/settings/profile", photoFileId === undefined ? rest : { ...rest, photoFileId });
  },

  async changePassword(_actor: Actor, current: string, next: string): Promise<void> {
    if (!current) throw new Error("Enter your current password.");
    if (next.length < 10) throw new Error("Use at least 10 characters for the new password.");
    if (next === current) throw new Error("The new password must be different.");
    await api.post("/auth/change-password", { current, next });
  },

  async preferences(_actor: Actor): Promise<Preferences> {
    return api.get<Preferences>("/settings/preferences");
  },

  async savePreferences(_actor: Actor, prefs: Preferences): Promise<void> {
    await api.put("/settings/preferences", prefs);
  },

  async sessions(): Promise<UserSession[]> {
    return api.get<UserSession[]>("/sessions");
  },

  async revokeSession(_actor: Actor, id: string | "others"): Promise<void> {
    await api.delete(`/sessions/${encodeURIComponent(id)}`);
  },

  async notificationPrefs(_actor: Actor): Promise<NotificationPrefs> {
    return api.get<NotificationPrefs>("/settings/notifications");
  },

  async saveNotificationPrefs(_actor: Actor, prefs: NotificationPrefs): Promise<void> {
    await api.put("/settings/notifications", prefs);
  },

  async activity(_actor: Actor): Promise<AuditEntry[]> {
    return api.get<AuditEntry[]>("/audit-logs");
  },
};
