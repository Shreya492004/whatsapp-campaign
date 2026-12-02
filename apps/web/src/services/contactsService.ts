import type { Contact, ContactInput, CustomField, CustomFieldType, ImportResult, ImportRow, Segment, Tag } from "../types/contacts";
import type { Actor } from "../types/team";
import { api } from "./apiClient";
import { matchesSegment } from "./audience";
import { setAudienceData } from "./audienceCache";

/** /api/v1/contacts, /tags, /custom-fields and /segments. */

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

interface RunStatus {
  id: string;
  status: "queued" | "running" | "done" | "failed";
  created?: number;
  skipped?: number;
  csv?: string;
  truncated?: boolean;
  error?: string;
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Polls a background run (CSV import or export) until it finishes. */
async function waitFor(path: string): Promise<RunStatus> {
  for (let attempt = 0; attempt < 600; attempt++) {
    const run = await api.get<RunStatus>(path);
    if (run.status === "done") return run;
    if (run.status === "failed") throw new Error(run.error ?? "The file couldn't be processed. Please try again.");
    await sleep(attempt < 10 ? 300 : 1000);
  }
  throw new Error("This is taking longer than expected. Check back in a few minutes.");
}

const enc = encodeURIComponent;

export const contactsService = {
  async list(_actor: Actor): Promise<ContactsSnapshot> {
    const snapshot = await api.get<ContactsSnapshot>("/contacts");
    setAudienceData(snapshot.contacts, snapshot.segments);
    return snapshot;
  },

  async detail(_actor: Actor, id: string): Promise<ContactDetail> {
    return api.get<ContactDetail>(`/contacts/${enc(id)}`);
  },

  async create(_actor: Actor, input: ContactInput): Promise<Contact> {
    return api.post<Contact>("/contacts", input);
  },

  async update(_actor: Actor, id: string, input: ContactInput): Promise<void> {
    await api.put(`/contacts/${enc(id)}`, input);
  },

  async remove(_actor: Actor, ids: string[]): Promise<void> {
    await api.post("/contacts/delete", { ids });
  },

  async addTag(_actor: Actor, ids: string[], tagId: string): Promise<void> {
    await api.post("/contacts/tag", { ids, tagId });
  },

  async optOut(_actor: Actor, id: string): Promise<void> {
    await api.post(`/contacts/${enc(id)}/opt-out`);
  },

  /** Validates a CSV (columns: name, phone, email, tags) and flags problems row by row. */
  async previewImport(_actor: Actor, text: string): Promise<ImportRow[]> {
    return api.post<ImportRow[]>("/contacts/import/preview", { text });
  },

  /** Runs the import as a background job on the server and waits for it. */
  async importRows(_actor: Actor, rows: ImportRow[], consentSource: string, fileBytes: number): Promise<ImportResult> {
    const run = await api.post<RunStatus>("/contacts/imports", { rows, consentSource, fileBytes });
    const done = await waitFor(`/contacts/imports/${enc(run.id)}`);
    return { created: done.created ?? 0, skipped: done.skipped ?? 0 };
  },

  /** Builds the CSV in a background job on the server and waits for it. */
  async exportCsv(_actor: Actor, contacts: Contact[]): Promise<{ csv: string; truncated: boolean }> {
    const run = await api.post<RunStatus>("/contacts/exports", { contactIds: contacts.map((c) => c.id) });
    const done = await waitFor(`/contacts/exports/${enc(run.id)}`);
    return { csv: done.csv ?? "", truncated: done.truncated ?? false };
  },

  async saveTag(_actor: Actor, name: string, id?: string): Promise<Tag> {
    return id ? api.put<Tag>(`/tags/${enc(id)}`, { name }) : api.post<Tag>("/tags", { name });
  },

  async deleteTag(_actor: Actor, id: string): Promise<void> {
    await api.delete(`/tags/${enc(id)}`);
  },

  async createField(_actor: Actor, label: string, type: CustomFieldType): Promise<CustomField> {
    return api.post<CustomField>("/custom-fields", { label, type });
  },

  async deleteField(_actor: Actor, id: string): Promise<void> {
    await api.delete(`/custom-fields/${enc(id)}`);
  },

  async saveSegment(_actor: Actor, input: { name: string; description: string; groups: Segment["groups"] }, id?: string): Promise<void> {
    if (id) await api.put(`/segments/${enc(id)}`, input);
    else await api.post("/segments", input);
  },

  async deleteSegment(_actor: Actor, id: string): Promise<void> {
    await api.delete(`/segments/${enc(id)}`);
  },

  segmentCount(segment: Segment, contacts: Contact[]): number {
    return contacts.filter((c) => matchesSegment(c, segment)).length;
  },
};
