import type { BadgeTone } from "../../components/common/Badge";
import type { CampaignAudience, CampaignStatus, RecipientStatus } from "../../types/campaigns";
import type { Segment, Tag } from "../../types/contacts";

export const CAMPAIGN_STATUS: Record<CampaignStatus, [BadgeTone, string]> = {
  draft: ["neutral", "Draft"],
  scheduled: ["brand", "Scheduled"],
  processing: ["warning", "Sending"],
  completed: ["success", "Completed"],
  paused: ["warning", "Paused"],
  failed: ["danger", "Failed"],
  cancelled: ["neutral", "Cancelled"],
};

export const RECIPIENT_STATUS: Record<RecipientStatus, [BadgeTone, string]> = {
  queued: ["neutral", "Queued"],
  sent: ["brand", "Sent"],
  delivered: ["success", "Delivered"],
  read: ["success", "Read"],
  failed: ["danger", "Failed"],
};

export function describeAudience(audience: CampaignAudience, tags: Tag[], segments: Segment[]): string {
  if (audience.type === "all") return "All contacts";
  if (audience.type === "segment") return `List: ${segments.find((s) => s.id === audience.segmentId)?.name ?? "deleted list"}`;
  const names = audience.tagIds.map((id) => tags.find((t) => t.id === id)?.name).filter(Boolean);
  return names.length ? `Tagged ${names.join(" or ")}` : "No tags chosen";
}

export function percent(part: number, whole: number): string {
  return whole ? `${Math.round((part / whole) * 100)}%` : "—";
}
