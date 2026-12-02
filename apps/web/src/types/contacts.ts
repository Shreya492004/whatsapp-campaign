export type ConsentStatus = "opted_in" | "opted_out" | "unknown";

export interface Contact {
  id: string;
  name: string;
  /** E.164 with country code, e.g. +919876543210. */
  phone: string;
  email: string | null;
  tagIds: string[];
  /** Custom-field values keyed by CustomField.key. */
  fields: Record<string, string>;
  consent: ConsentStatus;
  consentSource: string | null;
  consentAt: string | null;
  optedOutAt: string | null;
  createdAt: string;
  updatedAt: string;
  lastMessageAt: string | null;
}

export interface Tag {
  id: string;
  name: string;
}

export type CustomFieldType = "text" | "number" | "date";

export interface CustomField {
  id: string;
  key: string;
  label: string;
  type: CustomFieldType;
}

export type RuleOperator =
  | "equals"
  | "not_equals"
  | "exists"
  | "not_exists"
  | "lt"
  | "gt"
  | "lte"
  | "gte"
  | "contains"
  | "not_contains";

export interface SegmentCondition {
  /** "tag", "consent", "contact.name|phone|email" or "field.<custom field key>". */
  attribute: string;
  operator: RuleOperator;
  /** Tag id for tag conditions; unused for exists / not_exists. */
  value: string;
}

export interface Segment {
  id: string;
  name: string;
  description: string;
  /** A contact matches when every condition of any one group matches (AND within, OR between). */
  groups: SegmentCondition[][];
  createdAt: string;
}

export interface ContactInput {
  name: string;
  phone: string;
  email: string;
  tagIds: string[];
  fields: Record<string, string>;
  consent: ConsentStatus;
  consentSource: string;
}

export interface ImportRow {
  line: number;
  name: string;
  phone: string;
  email: string;
  tags: string[];
  problem: string | null;
}

export interface ImportResult {
  created: number;
  skipped: number;
}
