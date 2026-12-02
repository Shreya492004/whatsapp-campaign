import type { DelayUnit, EnrollmentStatus, SequenceStep } from "../types/sequences";

/**
 * Pure sequence timing shared with the API (apps/api/src/rules/sequences.rs)
 * through shared/fixtures/sequences.json.
 */

const MINUTE = 60_000;
const UNIT_MS: Record<DelayUnit, number> = { minutes: MINUTE, hours: 60 * MINUTE, days: 24 * 60 * MINUTE };

export function stepOffsetMs(steps: Pick<SequenceStep, "delay" | "unit">[], index: number): number {
  return steps.slice(0, index + 1).reduce((sum, s) => sum + s.delay * UNIT_MS[s.unit], 0);
}

export function describeDelay(step: Pick<SequenceStep, "delay" | "unit">, index: number): string {
  if (step.delay === 0) return index === 0 ? "Right after joining" : "Immediately after the previous step";
  const unit = step.delay === 1 ? step.unit.slice(0, -1) : step.unit;
  return `${step.delay} ${unit} after ${index === 0 ? "joining" : "the previous step"}`;
}

/** When step `index` is due: joining time, the waits so far, and any push-back. */
export function dueAtMs(enrolledAt: string, shiftMs: number, steps: Pick<SequenceStep, "delay" | "unit">[], index: number): number {
  return new Date(enrolledAt).getTime() + stepOffsetMs(steps, index) + shiftMs;
}

/**
 * How many steps an active enrolment has reached by `now`, and whether it ends:
 * steps due before the contact's first reply were sent; nothing after.
 */
export function advance(
  e: { enrolledAt: string; shiftMs: number; sent: number },
  steps: Pick<SequenceStep, "delay" | "unit">[],
  now: number,
  replyAt: number | null,
): { sent: number; status: EnrollmentStatus; exitReason: "replied" | null } {
  const cutoff = replyAt ?? now;
  let sent = e.sent;
  while (sent < steps.length && dueAtMs(e.enrolledAt, e.shiftMs, steps, sent) <= cutoff) sent++;
  if (replyAt !== null && sent < steps.length) return { sent, status: "exited", exitReason: "replied" };
  return { sent, status: sent >= steps.length ? "completed" : "active", exitReason: null };
}

/** Push-back that makes an overdue next step due exactly at `at` (0 when not overdue). */
export function holdShiftMs(e: { enrolledAt: string; shiftMs: number; sent: number }, steps: Pick<SequenceStep, "delay" | "unit">[], at: number): number {
  if (e.sent >= steps.length) return 0;
  const late = at - dueAtMs(e.enrolledAt, e.shiftMs, steps, e.sent);
  return late > 0 ? late : 0;
}
