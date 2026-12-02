import type { Contact, Segment, Tag } from "../types/contacts";
import type { Enrollment, Sequence, SequenceEntry } from "../types/sequences";
import type { Actor } from "../types/team";
import { api } from "./apiClient";
import { isEligible, matchesSegment } from "./audience";
import { contactsService } from "./contactsService";

/**
 * /api/v1/sequences. The server's scheduler enrols contacts, sends each due
 * step once and exits contacts who reply, opt out or leave the audience.
 */

export { describeDelay, stepOffsetMs } from "./sequenceRules";

export const MAX_STEPS = 10;

export type SequenceDraft = Pick<Sequence, "name" | "entry" | "steps" | "exitOnReply">;

export interface SequenceStats {
  enrolled: number;
  active: number;
  completed: number;
  exited: number;
  /** For each step: how many contacts received it, and how many are waiting for it. */
  steps: { sent: number; waiting: number }[];
}

export interface SequenceRow extends Sequence {
  stats: SequenceStats;
}

export interface EnrollmentRow extends Enrollment {
  contactName: string;
  nextStepAt: string | null;
}

/** Tags, saved lists and contacts for the entry picker and audience count. */
let lookups: { tags: Tag[]; segments: Segment[]; contacts: Contact[] } = { tags: [], segments: [], contacts: [] };

async function loadLookups(actor: Actor) {
  const snap = await contactsService.list(actor).catch(() => null);
  if (snap) lookups = { tags: snap.tags, segments: snap.segments, contacts: snap.contacts };
}

export function sequenceLookups() {
  return lookups;
}

function inAudience(contact: Contact, entry: SequenceEntry): boolean {
  if (entry.kind === "tag") return contact.tagIds.includes(entry.tagId);
  const segment = lookups.segments.find((s) => s.id === entry.segmentId);
  return !!segment && matchesSegment(contact, segment);
}

const id = (x: string) => encodeURIComponent(x);

export const sequencesService = {
  async list(actor: Actor): Promise<SequenceRow[]> {
    const [rows] = await Promise.all([api.get<SequenceRow[]>("/sequences"), loadLookups(actor)]);
    return rows;
  },

  async get(actor: Actor, sequenceId: string): Promise<{ sequence: SequenceRow; enrollments: EnrollmentRow[] }> {
    const [detail] = await Promise.all([
      api.get<{ sequence: SequenceRow; enrollments: EnrollmentRow[] }>(`/sequences/${id(sequenceId)}`),
      loadLookups(actor),
    ]);
    return detail;
  },

  /** How many opted-in contacts the entry rule would enrol right now (the server counts again). */
  audienceSize(entry: SequenceEntry): number {
    return lookups.contacts.filter((c) => isEligible(c) && inAudience(c, entry)).length;
  },

  async save(_actor: Actor, draft: SequenceDraft, sequenceId?: string): Promise<Sequence> {
    return sequenceId ? api.put<Sequence>(`/sequences/${id(sequenceId)}`, draft) : api.post<Sequence>("/sequences", draft);
  },

  /** Returns how many contacts who waited through a pause got their next message now. */
  async setEnabled(_actor: Actor, sequenceId: string, enabled: boolean): Promise<number> {
    const r = await api.post<{ released: number }>(`/sequences/${id(sequenceId)}/enabled`, { enabled });
    return r.released;
  },

  async remove(_actor: Actor, sequenceId: string): Promise<void> {
    await api.delete(`/sequences/${id(sequenceId)}`);
  },
};
