import type { Campaign, CampaignRecipient, CampaignStats, RecipientStatus } from "../types/campaigns";
import type { Contact } from "../types/contacts";
import { hash } from "../utils/time";

/**
 * Simulates the send queue and Meta status webhooks for the demo. Each
 * recipient gets a stable outcome from a hash, and progresses over a few
 * seconds after the campaign starts, so the UI can show live progress.
 */

const SPREAD_MS = 8000;
const DELIVER_AFTER_MS = 1500;
const READ_AFTER_MS = 4000;
export const SEND_DURATION_MS = SPREAD_MS + READ_AFTER_MS;

const FAILURES = [
  "131026 · Message undeliverable (number may not be on WhatsApp)",
  "131049 · Meta limited marketing messages to this user",
  "131047 · Re-engagement message outside the 24-hour window",
];

function outcome(campaignId: string, contactId: string): { final: RecipientStatus; offset: number; error: string | null } {
  const h = hash(campaignId + contactId);
  const roll = h % 100;
  const offset = ((h >> 7) % 1000) / 1000;
  if (roll < 5) return { final: "failed", offset, error: FAILURES[h % FAILURES.length] };
  if (roll < 11) return { final: "sent", offset, error: null };
  if (roll < 36) return { final: "delivered", offset, error: null };
  return { final: "read", offset, error: null };
}

export function buildRecipients(campaign: Campaign, eligible: Contact[]): CampaignRecipient[] {
  return eligible.map((c) => ({
    campaignId: campaign.id,
    contactId: c.id,
    name: c.name,
    phone: c.phone,
    status: "queued",
    error: null,
    updatedAt: campaign.startedAt ?? new Date().toISOString(),
  }));
}

const ORDER: RecipientStatus[] = ["queued", "sent", "delivered", "read"];

/** Recomputes recipient statuses for elapsed time since the campaign started. */
export function advanceRecipients(campaign: Campaign, recipients: CampaignRecipient[], now = Date.now()): CampaignRecipient[] {
  if (!campaign.startedAt) return recipients;
  const start = new Date(campaign.startedAt).getTime();
  const elapsed = now - start;
  return recipients.map((r) => {
    const { final, offset, error } = outcome(campaign.id, r.contactId);
    const sendAt = offset * SPREAD_MS;
    let status: RecipientStatus = "queued";
    let at = sendAt;
    if (elapsed >= sendAt) {
      if (final === "failed") {
        status = "failed";
      } else {
        status = "sent";
        if (elapsed >= sendAt + DELIVER_AFTER_MS && ORDER.indexOf(final) >= 2) {
          status = "delivered";
          at = sendAt + DELIVER_AFTER_MS;
        }
        if (elapsed >= sendAt + READ_AFTER_MS && final === "read") {
          status = "read";
          at = sendAt + READ_AFTER_MS;
        }
      }
    }
    return {
      ...r,
      status,
      error: status === "failed" ? error : null,
      updatedAt: status === "queued" ? r.updatedAt : new Date(start + at).toISOString(),
    };
  });
}

/** Whether a recipient replied: a stable share of those who read the message. */
export function hasReplied(r: CampaignRecipient): boolean {
  return r.status === "read" && hash(r.campaignId + r.contactId + "reply") % 100 < 38;
}

export function computeStats(recipients: CampaignRecipient[], excluded: number): CampaignStats {
  const count = (s: RecipientStatus) => recipients.filter((r) => r.status === s).length;
  const read = count("read");
  const replied = recipients.filter(hasReplied).length;
  const delivered = count("delivered") + read;
  const sent = count("sent") + delivered;
  return {
    total: recipients.length,
    queued: count("queued"),
    sent,
    delivered,
    read,
    failed: count("failed"),
    replied,
    excluded,
  };
}

export function isFinished(campaign: Campaign, now = Date.now()): boolean {
  return !!campaign.startedAt && now - new Date(campaign.startedAt).getTime() >= SEND_DURATION_MS;
}
