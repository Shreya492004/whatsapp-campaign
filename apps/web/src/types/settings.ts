export interface BusinessProfile {
  name: string;
  logoDataUrl: string | null;
  email: string;
  phone: string;
  address: string;
  timezone: string;
}

export interface PersonalProfile {
  name: string;
  email: string;
  photoDataUrl: string | null;
}

export interface Preferences {
  timezone: string;
  dateFormat: "DD/MM/YYYY" | "MM/DD/YYYY" | "YYYY-MM-DD";
  timeFormat: "12h" | "24h";
  language: "en";
}

export interface UserSession {
  id: string;
  device: string;
  location: string;
  lastActiveAt: string;
  current: boolean;
}

export type NotificationKind = "campaign" | "failed_messages" | "invitation" | "billing" | "system";

export type NotificationPrefs = Record<NotificationKind, { inApp: boolean; email: boolean }>;

export interface AppNotification {
  id: string;
  kind: NotificationKind;
  title: string;
  body: string;
  at: string;
  link: string | null;
  /** Member ids that have read it. */
  readBy: string[];
}
