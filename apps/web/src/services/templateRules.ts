import type { AuthSettings, TemplateButton, TemplateButtonType, TemplateInput, TemplateVariable } from "../types/templates";

/**
 * Structural rules for WhatsApp message templates, mirroring what Meta checks
 * when a template is submitted. The backend must run the same checks; these
 * give instant feedback in the builder.
 */

export const NAME_LIMIT = 512;
export const HEADER_LIMIT = 60;
export const BODY_LIMIT = 1024;
export const FOOTER_LIMIT = 60;
export const BUTTON_TEXT_LIMIT = 25;
export const URL_LIMIT = 2000;
export const OFFER_CODE_LIMIT = 15;
export const MAX_BUTTONS = 10;

/** Per-type button limits. */
export const BUTTON_LIMITS: Record<TemplateButtonType, number> = {
  quick_reply: MAX_BUTTONS,
  marketing_opt_out: 1,
  url: 2,
  phone: 1,
  copy_code: 1,
  otp: 1,
};

export const QUICK_REPLY_TYPES: TemplateButtonType[] = ["quick_reply", "marketing_opt_out"];

export const BUTTON_LABELS: Record<TemplateButtonType, string> = {
  quick_reply: "Custom quick reply",
  marketing_opt_out: "Marketing opt-out",
  url: "Visit website",
  phone: "Call phone number",
  copy_code: "Copy offer code",
  otp: "One-time passcode",
};

/** Placeholder numbers in order of appearance, e.g. [1, 2]. */
export function placeholdersIn(text: string): number[] {
  return [...text.matchAll(/\{\{(\d+)\}\}/g)].map((m) => Number(m[1]));
}

export const DEFAULT_AUTH: AuthSettings = {
  delivery: "copy_code",
  addSecurityRecommendation: true,
  expiryMinutes: 10,
  packageName: "",
  signatureHash: "",
};

/**
 * Authentication templates have fixed, non-editable text: the code, an
 * optional security note, an optional expiry note and one code button.
 */
export function authContent(auth: AuthSettings): Pick<TemplateInput, "body" | "footer" | "buttons" | "variables" | "headerFormat" | "header" | "headerMediaName"> {
  const variable: TemplateVariable = { index: 1, label: "Verification code", source: "otp.code", sample: "482913" };
  return {
    headerFormat: "none",
    header: "",
    headerMediaName: null,
    body: `{{1}} is your verification code.${auth.addSecurityRecommendation ? " For your security, do not share this code." : ""}`,
    footer: auth.expiryMinutes ? `This code expires in ${auth.expiryMinutes} minutes.` : "",
    buttons: [{ type: "otp", text: auth.delivery === "one_tap" ? "Autofill" : "Copy code", value: "" }],
    variables: [variable],
  };
}

/** Quick replies and call-to-action buttons must be grouped together; keeps quick replies first. */
export function groupButtons(buttons: TemplateButton[]): TemplateButton[] {
  const quick = buttons.filter((b) => QUICK_REPLY_TYPES.includes(b.type));
  const cta = buttons.filter((b) => !QUICK_REPLY_TYPES.includes(b.type));
  return [...quick, ...cta];
}

export function canAddButton(buttons: TemplateButton[], type: TemplateButtonType, category: TemplateInput["category"]): boolean {
  if (buttons.length >= MAX_BUTTONS) return false;
  if ((type === "copy_code" || type === "marketing_opt_out") && category !== "marketing") return false;
  if (type === "otp") return false;
  return buttons.filter((b) => b.type === type).length < BUTTON_LIMITS[type];
}

/** Normalises input: fixed text for authentication, grouped buttons, only used variables. */
export function cleanTemplateInput(input: TemplateInput): TemplateInput {
  if (input.category === "authentication" && input.auth) {
    return { ...input, ...authContent(input.auth) };
  }
  const used = new Set(placeholdersIn(input.body));
  return {
    ...input,
    auth: null,
    header: input.headerFormat === "text" ? input.header : "",
    headerMediaName: ["image", "video", "document"].includes(input.headerFormat) ? input.headerMediaName : null,
    buttons: groupButtons(input.buttons),
    variables: input.variables.filter((v) => used.has(v.index)).sort((a, b) => a.index - b.index),
  };
}

function wordsWithoutVariables(text: string): number {
  return text.replace(/\{\{\d+\}\}/g, " ").trim().split(/\s+/).filter(Boolean).length;
}

/** Problems that block submission. */
export function validateTemplate(input: TemplateInput): string[] {
  const errors: string[] = [];
  if (!input.name) errors.push("Give the template a name.");
  else if (!/^[a-z0-9_]+$/.test(input.name)) errors.push("Template names may use only lowercase letters, numbers and underscores.");
  else if (input.name.length > NAME_LIMIT) errors.push(`Template names must be ${NAME_LIMIT} characters or fewer.`);
  if (!input.accountId) errors.push("Choose the WhatsApp account this template belongs to.");

  if (input.category === "authentication") {
    const auth = input.auth;
    if (!auth) return [...errors, "Set up the passcode options."];
    if (auth.expiryMinutes !== null && (auth.expiryMinutes < 1 || auth.expiryMinutes > 90)) {
      errors.push("Code expiry must be between 1 and 90 minutes.");
    }
    if (auth.delivery === "one_tap") {
      if (!/^[a-zA-Z][\w]*(\.[a-zA-Z][\w]*)+$/.test(auth.packageName)) errors.push("Enter your Android app's package name, like com.example.app.");
      if (!/^[A-Za-z0-9+/]{11}$/.test(auth.signatureHash)) errors.push("Enter your app's 11-character signature hash.");
    }
    return errors;
  }

  // Header
  if (input.headerFormat === "text") {
    if (!input.header.trim()) errors.push("Add header text, or set the header to None.");
    if (input.header.length > HEADER_LIMIT) errors.push(`Header text must be ${HEADER_LIMIT} characters or fewer.`);
    if (/\{\{\d+\}\}/.test(input.header)) errors.push("Variables aren't supported in the header in this version.");
  }
  if (["image", "video", "document"].includes(input.headerFormat) && !input.headerMediaName) {
    errors.push(`Add a sample ${input.headerFormat} for the header. Meta uses it to review the template.`);
  }

  // Body
  const body = input.body.trim();
  if (!body) errors.push("Body text is required.");
  if (input.body.length > BODY_LIMIT) errors.push(`Body text must be ${BODY_LIMIT} characters or fewer.`);
  const used = [...new Set(placeholdersIn(input.body))].sort((a, b) => a - b);
  if (used.some((n, i) => n !== i + 1)) errors.push("Variables must be numbered in order: {{1}}, {{2}}, {{3}}…");
  if (/^\{\{\d+\}\}/.test(body) || /\{\{\d+\}\}$/.test(body)) errors.push("The body can't start or end with a variable.");
  if (/\{\{\d+\}\}\s*\{\{\d+\}\}/.test(body)) errors.push("Put some text between variables; two variables can't be side by side.");
  if (used.length && wordsWithoutVariables(body) < used.length * 3) {
    errors.push("This body has too many variables for its length. Add more text or remove a variable.");
  }
  for (const n of used) {
    const v = input.variables.find((x) => x.index === n);
    if (!v || !v.sample.trim()) errors.push(`Add a sample for {{${n}}}. Meta requires samples to review variables.`);
  }

  // Footer
  if (input.footer.length > FOOTER_LIMIT) errors.push(`Footer text must be ${FOOTER_LIMIT} characters or fewer.`);
  if (/\{\{\d+\}\}/.test(input.footer)) errors.push("The footer can't contain variables.");

  // Buttons
  if (input.buttons.length > MAX_BUTTONS) errors.push(`Templates can have up to ${MAX_BUTTONS} buttons.`);
  for (const type of Object.keys(BUTTON_LIMITS) as TemplateButtonType[]) {
    const count = input.buttons.filter((b) => b.type === type).length;
    if (count > BUTTON_LIMITS[type]) errors.push(`Only ${BUTTON_LIMITS[type]} "${BUTTON_LABELS[type]}" button${BUTTON_LIMITS[type] > 1 ? "s are" : " is"} allowed.`);
  }
  input.buttons.forEach((b, i) => {
    const label = `Button ${i + 1}`;
    if (!b.text.trim()) errors.push(`${label} needs text.`);
    if (b.text.length > BUTTON_TEXT_LIMIT) errors.push(`${label} text must be ${BUTTON_TEXT_LIMIT} characters or fewer.`);
    if (b.type === "url" && (!/^https:\/\/[^\s]+\.[^\s]+/.test(b.value) || b.value.length > URL_LIMIT)) errors.push(`${label} needs a valid https:// website link.`);
    if (b.type === "phone" && !/^\+[1-9]\d{7,14}$/.test(b.value.replace(/[\s-]/g, ""))) errors.push(`${label} needs a phone number with country code.`);
    if (b.type === "copy_code" && !new RegExp(`^[A-Za-z0-9]{1,${OFFER_CODE_LIMIT}}$`).test(b.value)) {
      errors.push(`${label} needs an offer code of up to ${OFFER_CODE_LIMIT} letters or numbers.`);
    }
    if ((b.type === "copy_code" || b.type === "marketing_opt_out") && input.category !== "marketing") {
      errors.push(`"${BUTTON_LABELS[b.type]}" buttons are only for Marketing templates.`);
    }
  });
  const texts = input.buttons.map((b) => b.text.trim().toLowerCase()).filter(Boolean);
  if (new Set(texts).size !== texts.length) errors.push("Each button needs different text.");
  return errors;
}

/** Advice that doesn't block submission. */
export function templateWarnings(input: TemplateInput): string[] {
  const warnings: string[] = [];
  if (input.category === "marketing" && !input.buttons.some((b) => b.type === "marketing_opt_out") && !/stop/i.test(input.footer + input.body)) {
    warnings.push("Add a Marketing opt-out button or a \"Reply STOP to opt out\" footer so customers can unsubscribe.");
  }
  if (input.category === "utility" && /(offer|sale|discount|% off|coupon|promo)/i.test(input.body)) {
    warnings.push("This reads like a promotion. Utility templates with promotional content are usually rejected; use Marketing instead.");
  }
  return warnings;
}
