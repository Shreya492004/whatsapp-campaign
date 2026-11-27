import type { AuditEntry } from "./team";

/** Whether Zenvora can currently send through this number. */
export type ConnectionStatus = "connected" | "pending" | "error";

/** Meta business verification state for the owning business portfolio. */
export type VerificationStatus = "verified" | "pending" | "unverified";

/** Meta phone-number quality rating (Green / Yellow / Red in Meta's UI). */
export type QualityRating = "high" | "medium" | "low" | "unknown";

export interface ConnectionError {
  code: string;
  message: string;
  hint: string;
}

export interface WhatsAppAccount {
  id: string;
  businessName: string;
  displayName: string;
  phoneNumber: string;
  wabaId: string;
  phoneNumberId: string;
  status: ConnectionStatus;
  verification: VerificationStatus;
  quality: QualityRating;
  messagingLimit: string;
  isDefault: boolean;
  connectedAt: string;
  connectedBy: string;
  lastWebhookAt: string | null;
  error: ConnectionError | null;
}

/**
 * What Embedded Signup hands back once the customer finishes in Meta's window.
 * In production the frontend only receives an authorization code plus the
 * WABA and phone number IDs; the backend exchanges the code for a token.
 */
export interface SignupResult {
  businessName: string;
  displayName: string;
  phoneNumber: string;
}

export interface WhatsAppSnapshot {
  accounts: WhatsAppAccount[];
  audit: AuditEntry[];
  accountLimit: number;
  planName: string;
}
