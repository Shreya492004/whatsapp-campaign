import type { Contact, Segment } from "../types/contacts";

/**
 * The contacts and saved lists last loaded from the API (GET /contacts).
 * Lets synchronous helpers such as the campaign wizard's eligibility count
 * work on server data; the server checks the audience again when launching.
 */
let cache: { contacts: Contact[]; segments: Segment[] } | null = null;

export function setAudienceData(contacts: Contact[], segments: Segment[]) {
  cache = { contacts, segments };
}

export function audienceData(): { contacts: Contact[]; segments: Segment[] } | null {
  return cache;
}

export function clearAudienceData() {
  cache = null;
}
