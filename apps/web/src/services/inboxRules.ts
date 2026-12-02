/**
 * Pure inbox rules shared with the API (apps/api/src/rules/inbox.rs) through
 * shared/fixtures/inbox.json.
 */

export const SERVICE_WINDOW_MS = 86_400_000;
const MINUTE = 60_000;
/** Author of messages the workspace sends by itself; they don't count as anyone's reply. */
export const AUTOMATIC_AUTHOR = "Automatic message";

export interface MentionCandidate {
  id: string;
  name: string;
  status: string;
}

/** Active teammates named as "@FirstName" or "@Full Name" in a note. */
export function mentionsIn(text: string, members: MentionCandidate[]): string[] {
  const lower = text.toLowerCase();
  // Each "@word" in the note, e.g. "@sofia" → "sofia".
  const handles = [...lower.matchAll(/@([\p{L}][\p{L}.'-]*)/gu)].map((m) => m[1]);
  return members
    .filter((m) => m.status === "active")
    .filter((m) => {
      const name = m.name.toLowerCase();
      return lower.includes(`@${name}`) || handles.includes(name.split(/\s+/)[0]);
    })
    .map((m) => m.id);
}

/** Free-form replies are allowed for 24 hours after the customer's last message. */
export function isWindowOpen(lastCustomerMessageAt: string | null, t = Date.now()): boolean {
  return !!lastCustomerMessageAt && t - new Date(lastCustomerMessageAt).getTime() < SERVICE_WINDOW_MS;
}

export interface WaitingMessage {
  direction: "in" | "out";
  at: string;
  author: string | null;
}

/** When the customer started waiting: their first message after our last reply. */
export function waitingSinceIn(status: string, blocked: boolean, messages: WaitingMessage[]): string | null {
  if (status === "resolved" || blocked) return null;
  let since: string | null = null;
  const ordered = messages.filter((m) => m.author !== AUTOMATIC_AUTHOR).sort((a, b) => a.at.localeCompare(b.at));
  for (const m of ordered) {
    if (m.direction === "out") since = null;
    else since ??= m.at;
  }
  return since;
}

/** Waiting longer than the reply target (null target: never overdue). */
export function isOverdueBy(since: string | null, targetMinutes: number | null, t = Date.now()): boolean {
  return since !== null && targetMinutes !== null && t - new Date(since).getTime() > targetMinutes * MINUTE;
}

/** Fills {name} and {first_name} from the contact. */
export function fillReply(text: string, contact: { name: string } | null): string {
  const name = contact?.name?.trim() || "there";
  return text.replaceAll("{name}", name).replaceAll("{first_name}", name.split(/\s+/)[0]);
}
