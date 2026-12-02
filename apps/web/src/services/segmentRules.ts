import type { Contact, CustomField, RuleOperator, Segment, SegmentCondition, Tag } from "../types/contacts";

/**
 * Saved-list conditions. Conditions inside a group are joined by AND; groups
 * are joined by OR. Anything incomplete matches nobody, so a broken list can
 * never silently grow to "everyone".
 */

export const OPERATOR_LABELS: Record<RuleOperator, string> = {
  equals: "Equal",
  not_equals: "Does not equal",
  exists: "Exist",
  not_exists: "Does not exist",
  lt: "Less than",
  gt: "Greater than",
  lte: "Less than or equal to",
  gte: "Greater than or equal to",
  contains: "Contains",
  not_contains: "Does not contain",
};

export type AttributeType = "text" | "number" | "date" | "tag" | "consent";

const OPERATORS: Record<AttributeType, RuleOperator[]> = {
  text: ["equals", "not_equals", "exists", "not_exists", "contains", "not_contains"],
  number: ["equals", "not_equals", "exists", "not_exists", "lt", "gt", "lte", "gte"],
  date: ["equals", "not_equals", "exists", "not_exists", "lt", "gt", "lte", "gte"],
  tag: ["equals", "not_equals", "exists", "not_exists"],
  consent: ["equals", "not_equals"],
};

export interface Attribute {
  id: string;
  label: string;
  type: AttributeType;
}

/** Everything a condition can check: tags, consent, built-in details and custom fields. */
export function segmentAttributes(fields: CustomField[]): Attribute[] {
  return [
    { id: "tag", label: "Tag", type: "tag" },
    { id: "consent", label: "Consent", type: "consent" },
    { id: "contact.name", label: "Name", type: "text" },
    { id: "contact.phone", label: "Phone", type: "text" },
    { id: "contact.email", label: "Email", type: "text" },
    ...fields.map((f): Attribute => ({ id: `field.${f.key}`, label: f.label, type: f.type })),
  ];
}

export function operatorsFor(type: AttributeType): RuleOperator[] {
  return OPERATORS[type];
}

export function needsValue(operator: RuleOperator): boolean {
  return operator !== "exists" && operator !== "not_exists";
}

function readValue(contact: Contact, attribute: string): string {
  if (attribute === "consent") return contact.consent;
  if (attribute === "contact.name") return contact.name;
  if (attribute === "contact.phone") return contact.phone;
  if (attribute === "contact.email") return contact.email ?? "";
  if (attribute.startsWith("field.")) return contact.fields[attribute.slice("field.".length)] ?? "";
  return "";
}

const toNumber = (v: string): number | null => (/^-?\d+(\.\d+)?$/.test(v) ? Number(v) : null);

/** A real calendar date written as YYYY-MM-DD, as a timestamp. */
function toDate(v: string): number | null {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(v)) return null;
  const t = Date.parse(`${v}T00:00:00Z`);
  return Number.isNaN(t) || new Date(t).toISOString().slice(0, 10) !== v ? null : t;
}

/** -1, 0 or 1 for two numbers or two dates; null when they can't be compared. */
function compare(a: string, b: string): number | null {
  const left = toNumber(a.replace(/,/g, "")) ?? toDate(a);
  const right = toNumber(b.replace(/,/g, "")) ?? toDate(b);
  if (left === null || right === null || (toDate(a) === null) !== (toDate(b) === null)) return null;
  return Math.sign(left - right);
}

/**
 * Text ignores upper and lower case. An empty value counts as "Does not
 * exist", so "Does not equal" and "Does not contain" match it, while the
 * greater/less than operators never do.
 */
export function matchesCondition(contact: Contact, condition: SegmentCondition): boolean {
  const { attribute, operator } = condition;
  const want = condition.value.trim();
  if (needsValue(operator) && !want) return false;

  if (attribute === "tag") {
    if (operator === "exists") return contact.tagIds.length > 0;
    if (operator === "not_exists") return contact.tagIds.length === 0;
    if (operator === "equals") return contact.tagIds.includes(want);
    if (operator === "not_equals") return !contact.tagIds.includes(want);
    return false;
  }

  // Phone numbers compare without spaces or punctuation.
  const clean = (v: string) => (attribute === "contact.phone" ? v.replace(/[\s()-]/g, "") : v.trim()).toLowerCase();
  const have = clean(readValue(contact, attribute));
  const target = clean(want);
  switch (operator) {
    case "exists":
      return have !== "";
    case "not_exists":
      return have === "";
    case "equals":
      return have === target;
    case "not_equals":
      return have !== target;
    case "contains":
      return have.includes(target);
    case "not_contains":
      return !have.includes(target);
    default: {
      const order = compare(have, target);
      if (order === null) return false;
      if (operator === "lt") return order < 0;
      if (operator === "gt") return order > 0;
      if (operator === "lte") return order <= 0;
      return order >= 0;
    }
  }
}

export function matchesGroups(contact: Contact, groups: Segment["groups"]): boolean {
  return groups.some((group) => group.length > 0 && group.every((c) => matchesCondition(contact, c)));
}

/** Throws a readable error for the first condition that can't be saved. */
export function validateGroups(groups: Segment["groups"], fields: CustomField[], tags: Tag[]) {
  if (groups.length === 0 || groups.some((g) => g.length === 0)) throw new Error("Add at least one condition.");
  const attributes = segmentAttributes(fields);
  for (const condition of groups.flat()) {
    const attribute = attributes.find((a) => a.id === condition.attribute);
    if (!attribute) throw new Error("A condition uses a field that no longer exists. Choose another.");
    if (!operatorsFor(attribute.type).includes(condition.operator)) throw new Error(`"${OPERATOR_LABELS[condition.operator]}" can't be used with ${attribute.label}.`);
    if (!needsValue(condition.operator)) continue;
    const value = condition.value.trim();
    if (attribute.type === "tag") {
      if (!tags.some((t) => t.id === value)) throw new Error("Choose a tag for every tag condition. Create tags under Tags & fields.");
    } else if (!value) throw new Error(`Enter a value for ${attribute.label}.`);
    else if (attribute.type === "number" && toNumber(value) === null) throw new Error(`${attribute.label} needs a number.`);
    else if (attribute.type === "date" && toDate(value) === null) throw new Error(`${attribute.label} needs a date.`);
  }
}
