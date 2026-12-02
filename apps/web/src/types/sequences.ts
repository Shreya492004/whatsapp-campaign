export type DelayUnit = "minutes" | "hours" | "days";

export interface SequenceStep {
  id: string;
  /** Wait after the previous step (or after enrolment, for the first step). */
  delay: number;
  unit: DelayUnit;
  templateId: string;
}

export type SequenceEntry = { kind: "tag"; tagId: string } | { kind: "segment"; segmentId: string };

/** A drip campaign: timed template messages sent one after another to each enrolled contact. */
export interface Sequence {
  id: string;
  name: string;
  enabled: boolean;
  entry: SequenceEntry;
  steps: SequenceStep[];
  /** Stop the sequence for a contact as soon as they reply. */
  exitOnReply: boolean;
  createdAt: string;
  updatedAt: string;
}

export type EnrollmentStatus = "active" | "completed" | "exited";

export interface Enrollment {
  sequenceId: string;
  contactId: string;
  enrolledAt: string;
  /** Number of steps already sent. */
  sent: number;
  /** How far this contact's schedule has been pushed back, e.g. by a pause. */
  shiftMs?: number;
  status: EnrollmentStatus;
  exitReason: "replied" | "opted_out" | "left_audience" | null;
  updatedAt: string;
}
