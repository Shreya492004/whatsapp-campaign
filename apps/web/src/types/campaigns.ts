export type CampaignStatus =
  | "draft"
  | "scheduled"
  | "processing"
  | "completed"
  | "paused"
  | "failed"
  | "cancelled";

export type RecipientStatus = "queued" | "sent" | "delivered" | "read" | "failed";

export type AudienceType = "all" | "tags" | "segment";

export interface CampaignAudience {
  type: AudienceType;
  tagIds: string[];
  segmentId: string | null;
}

export interface CampaignStats {
  total: number;
  queued: number;
  sent: number;
  delivered: number;
  read: number;
  failed: number;
  /** Recipients who replied after receiving the campaign. */
  replied: number;
  /** Contacts excluded for opt-out or missing consent. */
  excluded: number;
}

export interface Campaign {
  id: string;
  name: string;
  accountId: string;
  templateId: string;
  audience: CampaignAudience;
  /** Placeholder index -> data source ("contact.name", "field.city"). */
  variableMap: Record<number, string>;
  scheduledAt: string | null;
  timezone: string;
  status: CampaignStatus;
  createdBy: string;
  createdAt: string;
  startedAt: string | null;
  completedAt: string | null;
  stats: CampaignStats;
}

export interface CampaignRecipient {
  campaignId: string;
  contactId: string;
  name: string;
  phone: string;
  status: RecipientStatus;
  error: string | null;
  updatedAt: string;
}

export interface EligibilitySummary {
  matched: number;
  optedOut: number;
  noConsent: number;
  eligible: number;
}

export interface CampaignDraft {
  name: string;
  accountId: string;
  templateId: string;
  audience: CampaignAudience;
  variableMap: Record<number, string>;
}
