/**
 * Message template model, following the structure of WhatsApp Business
 * message templates: category → header / body / footer / buttons, with
 * numbered variables and sample values for review.
 */

export type TemplateCategory = "marketing" | "utility" | "authentication";
export type TemplateStatus = "draft" | "pending" | "approved" | "rejected" | "paused";

export type TemplateLanguage =
  | "en"
  | "en_US"
  | "en_GB"
  | "hi"
  | "bn"
  | "gu"
  | "kn"
  | "ml"
  | "mr"
  | "pa"
  | "ta"
  | "te"
  | "ur"
  | "ar"
  | "es"
  | "pt_BR"
  | "fr"
  | "de"
  | "id";

/** Optional header shown above the body. Media headers need a sample file for review. */
export type HeaderFormat = "none" | "text" | "image" | "video" | "document" | "location";

export interface TemplateVariable {
  /** Placeholder number: {{index}}. */
  index: number;
  /** Friendly label shown to business users, e.g. "Customer Name". */
  label: string;
  /** Data source: "contact.name", "contact.phone", "contact.email" or "field.<key>". */
  source: string;
  /** Example value submitted for review and used in previews. */
  sample: string;
}

/**
 * - quick_reply: custom reply button.
 * - marketing_opt_out: quick reply that lets the customer stop marketing messages.
 * - url: "Visit website" call-to-action (static https link).
 * - phone: "Call phone number" call-to-action.
 * - copy_code: "Copy offer code" (marketing); value is the code.
 * - otp: the one-time-passcode button of authentication templates.
 */
export type TemplateButtonType = "quick_reply" | "marketing_opt_out" | "url" | "phone" | "copy_code" | "otp";

export interface TemplateButton {
  type: TemplateButtonType;
  text: string;
  value: string;
}

/** Settings for authentication (one-time passcode) templates, whose text is fixed. */
export interface AuthSettings {
  delivery: "copy_code" | "one_tap";
  addSecurityRecommendation: boolean;
  /** Minutes until the code expires (1–90), or null for no expiry note. */
  expiryMinutes: number | null;
  /** Android app details, required for one-tap autofill. */
  packageName: string;
  signatureHash: string;
}

export interface MessageTemplate {
  id: string;
  name: string;
  language: TemplateLanguage;
  category: TemplateCategory;
  accountId: string;
  headerFormat: HeaderFormat;
  /** Header text when headerFormat is "text". */
  header: string;
  /** Sample file name for media headers (image/video/document). */
  headerMediaName: string | null;
  body: string;
  footer: string;
  buttons: TemplateButton[];
  variables: TemplateVariable[];
  auth: AuthSettings | null;
  status: TemplateStatus;
  rejectionReason: string | null;
  submittedAt: string | null;
  updatedAt: string;
}

export type TemplateInput = Omit<MessageTemplate, "id" | "status" | "rejectionReason" | "submittedAt" | "updatedAt">;
