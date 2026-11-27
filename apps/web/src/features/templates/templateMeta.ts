import type { BadgeTone } from "../../components/common/Badge";
import type { IconName } from "../../components/icons/Icon";
import type { Contact, CustomField } from "../../types/contacts";
import type { HeaderFormat, TemplateCategory, TemplateLanguage, TemplateStatus } from "../../types/templates";

export const CATEGORY_LABELS: Record<TemplateCategory, string> = {
  marketing: "Marketing",
  utility: "Utility",
  authentication: "Authentication",
};

/** Category cards in the "Set up" step: what each is for, its type and examples. */
export const CATEGORY_INFO: Record<TemplateCategory, { icon: IconName; description: string; type: string; typeDescription: string; examples: string }> = {
  marketing: {
    icon: "send",
    description: "Promotions, offers, announcements and updates that build awareness or bring customers back.",
    type: "Custom",
    typeDescription: "Text or media with any mix of quick replies, website, call and offer-code buttons.",
    examples: "Sales, new arrivals, event invitations, welcome messages",
  },
  utility: {
    icon: "file",
    description: "Messages about something the customer already started: an order, booking, payment or account.",
    type: "Custom",
    typeDescription: "Transactional updates with optional media and buttons. No promotional content.",
    examples: "Order confirmations, delivery updates, payment reminders, appointment reminders",
  },
  authentication: {
    icon: "shield",
    description: "One-time passcodes that verify a login, sign-up or transaction.",
    type: "One-time passcode",
    typeDescription: "Fixed wording with a Copy code or one-tap autofill button. Only the options can be changed.",
    examples: "Login codes, sign-up verification, payment approval",
  },
};

export const LANGUAGE_LABELS: Record<TemplateLanguage, string> = {
  en: "English",
  en_US: "English (US)",
  en_GB: "English (UK)",
  hi: "Hindi",
  bn: "Bengali",
  gu: "Gujarati",
  kn: "Kannada",
  ml: "Malayalam",
  mr: "Marathi",
  pa: "Punjabi",
  ta: "Tamil",
  te: "Telugu",
  ur: "Urdu",
  ar: "Arabic",
  es: "Spanish",
  pt_BR: "Portuguese (Brazil)",
  fr: "French",
  de: "German",
  id: "Indonesian",
};

export const HEADER_LABELS: Record<HeaderFormat, string> = {
  none: "None",
  text: "Text",
  image: "Image",
  video: "Video",
  document: "Document",
  location: "Location",
};

export const MEDIA_ACCEPT: Partial<Record<HeaderFormat, string>> = {
  image: "image/jpeg,image/png",
  video: "video/mp4",
  document: "application/pdf",
};

export const STATUS_META: Record<TemplateStatus, [BadgeTone, string]> = {
  draft: ["neutral", "Draft"],
  pending: ["warning", "In review"],
  approved: ["success", "Approved"],
  rejected: ["danger", "Rejected"],
  paused: ["danger", "Paused"],
};

export interface VariableSource {
  source: string;
  label: string;
  sample: string;
}

/** Friendly variables a business user can insert (plan §6.4). */
export function variableSources(customFields: CustomField[], contacts: Contact[]): VariableSource[] {
  const sampleFor = (key: string) => contacts.find((c) => c.fields[key])?.fields[key] ?? "Sample";
  return [
    { source: "contact.name", label: "Customer Name", sample: "Alex" },
    { source: "contact.full_name", label: "Customer Full Name", sample: "Alex Johnson" },
    { source: "contact.phone", label: "Phone Number", sample: "+919876543210" },
    { source: "contact.email", label: "Email", sample: "alex@example.com" },
    ...customFields.map((f) => ({ source: `field.${f.key}`, label: f.label, sample: sampleFor(f.key) })),
  ];
}
