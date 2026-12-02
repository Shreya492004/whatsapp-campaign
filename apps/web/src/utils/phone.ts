/** Pure phone helpers, shared with the API through shared/fixtures. */

/** Digits only, with a leading + — used to compare numbers. */
export function normalizePhone(value: string): string {
  const trimmed = value.trim();
  return (trimmed.startsWith("+") ? "+" : "") + trimmed.replace(/\D/g, "");
}

export function isValidPhone(value: string): boolean {
  return /^\+[1-9]\d{7,14}$/.test(normalizePhone(value));
}

/** "+91 98200 12345" → "+91 •••••••345". */
export function maskPhone(phone: string): string {
  const compact = phone.replace(/[\s()-]/g, "");
  // Keep the country code (best effort: the part before the first space, if the number had one).
  const firstPart = phone.trim().split(/\s+/)[0];
  const country = phone.trim().startsWith("+") && firstPart.length <= 4 && phone.trim().includes(" ") ? firstPart : "";
  const digits = compact.replace(/\D/g, "");
  const hidden = Math.max(4, digits.length - country.replace(/\D/g, "").length - 3);
  return `${country} ${"•".repeat(hidden)}${digits.slice(-3)}`.trim();
}
