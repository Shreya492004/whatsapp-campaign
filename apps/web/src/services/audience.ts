import type { CampaignAudience, EligibilitySummary } from "../types/campaigns";
import type { Contact, Segment, SegmentRule } from "../types/contacts";

/** Pure audience logic shared by Contacts (segments) and Campaigns. */

export function matchesRule(contact: Contact, rule: SegmentRule): boolean {
  switch (rule.kind) {
    case "tag":
      return contact.tagIds.includes(rule.tagId);
    case "consent":
      return contact.consent === rule.consent;
    case "field":
      return (contact.fields[rule.key] ?? "").toLowerCase() === rule.value.trim().toLowerCase();
  }
}

export function matchesSegment(contact: Contact, segment: Segment): boolean {
  return segment.rules.every((rule) => matchesRule(contact, rule));
}

export function resolveAudience(audience: CampaignAudience, contacts: Contact[], segments: Segment[]): Contact[] {
  switch (audience.type) {
    case "all":
      return contacts;
    case "tags":
      return contacts.filter((c) => audience.tagIds.some((t) => c.tagIds.includes(t)));
    case "segment": {
      const segment = segments.find((s) => s.id === audience.segmentId);
      return segment ? contacts.filter((c) => matchesSegment(c, segment)) : [];
    }
  }
}

/** Only contacts with recorded opt-in may receive campaign messages. */
export function isEligible(contact: Contact): boolean {
  return contact.consent === "opted_in";
}

export function summarizeEligibility(matched: Contact[]): EligibilitySummary {
  return {
    matched: matched.length,
    optedOut: matched.filter((c) => c.consent === "opted_out").length,
    noConsent: matched.filter((c) => c.consent === "unknown").length,
    eligible: matched.filter(isEligible).length,
  };
}

/** Resolves a variable data source for a contact, e.g. "field.city". */
export function resolveSource(contact: Contact, source: string, fallback = ""): string {
  if (source === "contact.name") return contact.name.split(" ")[0];
  if (source === "contact.full_name") return contact.name;
  if (source === "contact.phone") return contact.phone;
  if (source === "contact.email") return contact.email ?? fallback;
  if (source.startsWith("field.")) return contact.fields[source.slice(6)] || fallback;
  return fallback;
}

/** Replaces {{n}} placeholders with values. */
export function fillPlaceholders(text: string, values: Record<number, string>): string {
  return text.replace(/\{\{(\d+)\}\}/g, (_, n: string) => values[Number(n)] ?? `{{${n}}}`);
}
