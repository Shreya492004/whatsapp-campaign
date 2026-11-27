import type { Contact, ContactInput, CustomField, CustomFieldType, ImportResult, ImportRow, Segment, SegmentRule, Tag } from "../types/contacts";
import type { Actor } from "../types/team";
import { isValidEmail, normalizeEmail } from "../utils/format";
import { parseCsv, toCsv } from "../utils/csv";
import { matchesSegment } from "./audience";
import { currentPlan, delay, newId, now, recordAudit, requirePermission, requireQuota } from "./serviceUtils";
import { db } from "./store";
import { isValidPhone, normalizePhone } from "./whatsappService";

/** Stand-in for /api/v1/contacts, /tags, /custom-fields and /segments. */

export interface ContactsSnapshot {
  contacts: Contact[];
  tags: Tag[];
  customFields: CustomField[];
  segments: Segment[];
  limits: { tags: number | null; customFields: number | null; segments: number | null };
  planName: string;
  csvExport: "limited" | "full";
}

export interface ContactDetail {
  contact: Contact;
  conversations: { id: string; status: string; lastMessageAt: string; preview: string }[];
  campaigns: { id: string; name: string; status: string; at: string }[];
}

export const EXPORT_LIMIT_ROWS = 100;

function validateInput(input: ContactInput, ignoreId?: string): { phone: string; email: string | null } {
  if (!input.name.trim()) throw new Error("Name is required.");
  if (!isValidPhone(input.phone)) throw new Error("Enter the phone number with country code, like +91 98765 43210.");
  const phone = normalizePhone(input.phone);
  const duplicate = db.contacts.find((c) => c.phone === phone && c.id !== ignoreId);
  if (duplicate) throw new Error(`A contact with this phone number already exists: ${duplicate.name}.`);
  const email = input.email.trim() ? normalizeEmail(input.email) : null;
  if (email && !isValidEmail(email)) throw new Error("Enter a valid email address.");
  return { phone, email };
}

function slugify(label: string): string {
  return label.trim().toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "");
}

export const contactsService = {
  async list(actor: Actor): Promise<ContactsSnapshot> {
    await delay();
    requirePermission(actor, "contacts:view");
    const plan = currentPlan();
    return {
      contacts: structuredClone(db.contacts),
      tags: structuredClone(db.tags),
      customFields: structuredClone(db.customFields),
      segments: structuredClone(db.segments),
      limits: { tags: plan.limits.tags, customFields: plan.limits.customFields, segments: plan.limits.segments },
      planName: plan.name,
      csvExport: plan.features.csvExport,
    };
  },

  async detail(actor: Actor, id: string): Promise<ContactDetail> {
    await delay(150);
    requirePermission(actor, "contacts:view");
    const contact = db.contacts.find((c) => c.id === id);
    if (!contact) throw new Error("Contact not found.");
    return {
      contact: structuredClone(contact),
      conversations: db.conversations
        .filter((c) => c.contactId === id)
        .map((c) => ({ id: c.id, status: c.status, lastMessageAt: c.lastMessageAt, preview: c.lastMessagePreview })),
      campaigns: db.recipients
        .filter((r) => r.contactId === id)
        .map((r) => ({
          id: r.campaignId,
          name: db.campaigns.find((c) => c.id === r.campaignId)?.name ?? "Campaign",
          status: r.status,
          at: r.updatedAt,
        })),
    };
  },

  async create(actor: Actor, input: ContactInput): Promise<Contact> {
    await delay();
    requirePermission(actor, "contacts:manage");
    const { phone, email } = validateInput(input);
    const t = now();
    const contact: Contact = {
      id: newId("c"),
      name: input.name.trim(),
      phone,
      email,
      tagIds: input.tagIds,
      fields: input.fields,
      consent: input.consent,
      consentSource: input.consent === "unknown" ? null : input.consentSource.trim() || "Added manually",
      consentAt: input.consent === "unknown" ? null : t,
      optedOutAt: input.consent === "opted_out" ? t : null,
      createdAt: t,
      updatedAt: t,
      lastMessageAt: null,
    };
    db.contacts = [contact, ...db.contacts];
    recordAudit(actor, "contacts", `added contact ${contact.name}`);
    return structuredClone(contact);
  },

  async update(actor: Actor, id: string, input: ContactInput): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    const existing = db.contacts.find((c) => c.id === id);
    if (!existing) throw new Error("Contact not found.");
    const { phone, email } = validateInput(input, id);
    const t = now();
    const consentChanged = existing.consent !== input.consent;
    db.contacts = db.contacts.map((c) =>
      c.id === id
        ? {
            ...c,
            name: input.name.trim(),
            phone,
            email,
            tagIds: input.tagIds,
            fields: input.fields,
            consent: input.consent,
            consentSource: consentChanged ? input.consentSource.trim() || "Updated manually" : c.consentSource,
            consentAt: consentChanged ? t : c.consentAt,
            optedOutAt: input.consent === "opted_out" ? (c.optedOutAt ?? t) : null,
            updatedAt: t,
          }
        : c,
    );
    if (consentChanged) recordAudit(actor, "contacts", `changed consent for ${existing.name} to ${input.consent.replace("_", " ")}`);
  },

  async remove(actor: Actor, ids: string[]): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    db.contacts = db.contacts.filter((c) => !ids.includes(c.id));
    recordAudit(actor, "contacts", `deleted ${ids.length} contact${ids.length === 1 ? "" : "s"}`);
  },

  async addTag(actor: Actor, ids: string[], tagId: string): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    db.contacts = db.contacts.map((c) =>
      ids.includes(c.id) && !c.tagIds.includes(tagId) ? { ...c, tagIds: [...c.tagIds, tagId], updatedAt: now() } : c,
    );
  },

  async optOut(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    const t = now();
    const contact = db.contacts.find((c) => c.id === id);
    db.contacts = db.contacts.map((c) =>
      c.id === id ? { ...c, consent: "opted_out", optedOutAt: t, consentSource: "Opted out manually", consentAt: t, updatedAt: t } : c,
    );
    recordAudit(actor, "contacts", `opted out ${contact?.name ?? "a contact"} from messages`);
  },

  /** Validates a CSV (columns: name, phone, email, tags) and flags problems row by row. */
  async previewImport(actor: Actor, text: string): Promise<ImportRow[]> {
    await delay(300);
    requirePermission(actor, "contacts:manage");
    const rows = parseCsv(text);
    if (rows.length === 0) throw new Error("The file is empty.");
    const header = rows[0].map((h) => h.trim().toLowerCase());
    const col = (name: string) => header.indexOf(name);
    if (col("name") < 0 || col("phone") < 0) throw new Error("The first row must include \"name\" and \"phone\" columns.");
    const seen = new Set<string>();
    return rows.slice(1).map((r, i) => {
      const cell = (name: string) => (col(name) >= 0 ? (r[col(name)] ?? "").trim() : "");
      const name = cell("name");
      const phoneRaw = cell("phone");
      const email = cell("email");
      const phone = normalizePhone(phoneRaw);
      let problem: string | null = null;
      if (!name) problem = "Missing name";
      else if (!isValidPhone(phoneRaw)) problem = "Phone needs a country code (e.g. +91…)";
      else if (seen.has(phone)) problem = "Duplicate phone in this file";
      else if (db.contacts.some((c) => c.phone === phone)) problem = "Already a contact (skipped)";
      else if (email && !isValidEmail(email)) problem = "Invalid email";
      seen.add(phone);
      return {
        line: i + 2,
        name,
        phone,
        email,
        tags: cell("tags").split(/[;|]/).map((t) => t.trim()).filter(Boolean),
        problem,
      };
    });
  },

  async importRows(actor: Actor, rows: ImportRow[], consentSource: string, fileBytes: number): Promise<ImportResult> {
    await delay(500);
    requirePermission(actor, "contacts:manage");
    const valid = rows.filter((r) => !r.problem);
    const t = now();
    const tagLimit = currentPlan().limits.tags;
    const created: Contact[] = valid.map((r) => {
      const tagIds = r.tags.flatMap((name) => {
        let tag = db.tags.find((x) => x.name.toLowerCase() === name.toLowerCase());
        if (!tag && (tagLimit === null || db.tags.length < tagLimit)) {
          tag = { id: newId("t"), name };
          db.tags = [...db.tags, tag];
        }
        return tag ? [tag.id] : [];
      });
      return {
        id: newId("c"),
        name: r.name,
        phone: r.phone,
        email: r.email ? normalizeEmail(r.email) : null,
        tagIds,
        fields: {},
        consent: "opted_in",
        consentSource,
        consentAt: t,
        optedOutAt: null,
        createdAt: t,
        updatedAt: t,
        lastMessageAt: null,
      };
    });
    db.contacts = [...created, ...db.contacts];
    db.storageUsedBytes += fileBytes;
    recordAudit(actor, "contacts", `imported ${created.length} contacts from CSV`);
    return { created: created.length, skipped: rows.length - created.length };
  },

  async exportCsv(actor: Actor, contacts: Contact[]): Promise<{ csv: string; truncated: boolean }> {
    await delay(200);
    requirePermission(actor, "contacts:export");
    const limited = currentPlan().features.csvExport === "limited";
    const rows = limited ? contacts.slice(0, EXPORT_LIMIT_ROWS) : contacts;
    const tagName = (id: string) => db.tags.find((t) => t.id === id)?.name ?? "";
    const fieldKeys = db.customFields.map((f) => f.key);
    const csv = toCsv(
      ["name", "phone", "email", "tags", "consent", "consent_source", "consent_at", "opted_out_at", ...fieldKeys, "created_at"],
      rows.map((c) => [
        c.name,
        c.phone,
        c.email ?? "",
        c.tagIds.map(tagName).join(";"),
        c.consent,
        c.consentSource ?? "",
        c.consentAt ?? "",
        c.optedOutAt ?? "",
        ...fieldKeys.map((k) => c.fields[k] ?? ""),
        c.createdAt,
      ]),
    );
    recordAudit(actor, "contacts", `exported ${rows.length} contacts to CSV`);
    return { csv, truncated: rows.length < contacts.length };
  },

  async saveTag(actor: Actor, name: string, id?: string): Promise<Tag> {
    await delay();
    requirePermission(actor, "contacts:manage");
    const clean = name.trim();
    if (!clean) throw new Error("Enter a tag name.");
    if (db.tags.some((t) => t.name.toLowerCase() === clean.toLowerCase() && t.id !== id)) throw new Error("A tag with this name already exists.");
    if (id) {
      db.tags = db.tags.map((t) => (t.id === id ? { ...t, name: clean } : t));
      return { id, name: clean };
    } else {
      requireQuota(db.tags.length, currentPlan().limits.tags, "tags");
      const tag = { id: newId("t"), name: clean };
      db.tags = [...db.tags, tag];
      return tag;
    }
  },

  async deleteTag(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    db.tags = db.tags.filter((t) => t.id !== id);
    db.contacts = db.contacts.map((c) => (c.tagIds.includes(id) ? { ...c, tagIds: c.tagIds.filter((t) => t !== id) } : c));
    db.segments = db.segments.map((s) => ({ ...s, rules: s.rules.filter((r) => !(r.kind === "tag" && r.tagId === id)) }));
  },

  async createField(actor: Actor, label: string, type: CustomFieldType): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    const key = slugify(label);
    if (!key) throw new Error("Enter a field name.");
    if (db.customFields.some((f) => f.key === key)) throw new Error("A field with this name already exists.");
    requireQuota(db.customFields.length, currentPlan().limits.customFields, "custom fields");
    db.customFields = [...db.customFields, { id: newId("f"), key, label: label.trim(), type }];
  },

  async deleteField(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    const field = db.customFields.find((f) => f.id === id);
    if (!field) return;
    if (db.templates.some((t) => t.variables.some((v) => v.source === `field.${field.key}`))) {
      throw new Error(`"${field.label}" is used by a template variable. Change the template first.`);
    }
    db.customFields = db.customFields.filter((f) => f.id !== id);
  },

  async saveSegment(actor: Actor, input: { name: string; description: string; rules: SegmentRule[] }, id?: string): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    if (!input.name.trim()) throw new Error("Enter a list name.");
    if (input.rules.length === 0) throw new Error("Add at least one rule.");
    if (id) {
      db.segments = db.segments.map((s) => (s.id === id ? { ...s, ...input, name: input.name.trim() } : s));
    } else {
      requireQuota(db.segments.length, currentPlan().limits.segments, "saved segments");
      db.segments = [...db.segments, { id: newId("s"), ...input, name: input.name.trim(), createdAt: now() }];
    }
    recordAudit(actor, "contacts", `${id ? "updated" : "created"} saved list ${input.name.trim()}`);
  },

  async deleteSegment(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "contacts:manage");
    if (db.campaigns.some((c) => c.audience.segmentId === id && (c.status === "scheduled" || c.status === "processing"))) {
      throw new Error("A scheduled or sending campaign uses this list.");
    }
    db.segments = db.segments.filter((s) => s.id !== id);
  },

  segmentCount(segment: Segment, contacts: Contact[]): number {
    return contacts.filter((c) => matchesSegment(c, segment)).length;
  },
};
