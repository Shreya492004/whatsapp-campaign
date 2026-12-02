import type { Segment, Tag } from "../../types/contacts";
import type { EnrollmentRow } from "../../services/sequencesService";
import type { SequenceEntry } from "../../types/sequences";

export function entryLabel(entry: SequenceEntry, tags: Tag[], segments: Segment[]): string {
  return entry.kind === "tag"
    ? `Joins when tagged "${tags.find((t) => t.id === entry.tagId)?.name ?? "deleted tag"}"`
    : `Joins when in list "${segments.find((s) => s.id === entry.segmentId)?.name ?? "deleted list"}"`;
}

export const EXIT_REASON: Record<NonNullable<EnrollmentRow["exitReason"]>, string> = {
  replied: "Replied",
  opted_out: "Opted out",
  left_audience: "Left the audience",
};

export function resumeMessage(base: string, caughtUp: number): string {
  if (caughtUp === 0) return base;
  const who = caughtUp === 1 ? "1 waiting contact got their" : `${caughtUp} waiting contacts got their`;
  return `${base} ${who} next message; later ones follow the usual gaps.`;
}
