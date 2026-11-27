import type { LibraryTemplate } from "../config/templateLibrary";
import type { MessageTemplate, TemplateInput } from "../types/templates";
import type { Actor } from "../types/team";
import { currentPlan, delay, newId, now, recordAudit, requirePermission, requireQuota } from "./serviceUtils";
import { db } from "./store";
import { authContent, groupButtons, placeholdersIn, validateTemplate } from "./templateRules";

/** Stand-in for /api/v1/templates plus Meta submission and status sync. */

export { BODY_LIMIT, FOOTER_LIMIT, HEADER_LIMIT, placeholdersIn, validateTemplate } from "./templateRules";

function find(id: string): MessageTemplate {
  const t = db.templates.find((x) => x.id === id);
  if (!t) throw new Error("Template not found.");
  return t;
}

/** Normalises input: fixed text for authentication, grouped buttons, only used variables. */
function clean(input: TemplateInput): TemplateInput {
  if (input.category === "authentication" && input.auth) {
    return { ...input, ...authContent(input.auth) };
  }
  const used = new Set(placeholdersIn(input.body));
  return {
    ...input,
    auth: null,
    header: input.headerFormat === "text" ? input.header : "",
    headerMediaName: ["image", "video", "document"].includes(input.headerFormat) ? input.headerMediaName : null,
    buttons: groupButtons(input.buttons),
    variables: input.variables.filter((v) => used.has(v.index)).sort((a, b) => a.index - b.index),
  };
}

export const templatesService = {
  async list(actor: Actor): Promise<MessageTemplate[]> {
    await delay();
    requirePermission(actor, "templates:view");
    return structuredClone(db.templates);
  },

  async get(actor: Actor, id: string): Promise<MessageTemplate> {
    await delay(150);
    requirePermission(actor, "templates:view");
    return structuredClone(find(id));
  },

  /**
   * Approved templates that can be sent to customers from campaigns and the
   * inbox. Authentication templates are excluded: they're sent by your own
   * systems when someone requests a code.
   */
  listApproved(): MessageTemplate[] {
    return structuredClone(db.templates.filter((t) => t.status === "approved" && t.category !== "authentication"));
  },

  async saveDraft(actor: Actor, input: TemplateInput, id?: string): Promise<MessageTemplate> {
    await delay();
    requirePermission(actor, "templates:manage");
    const data = clean(input);
    if (!/^[a-z0-9_]{1,512}$/.test(data.name)) throw new Error("Name may use only lowercase letters, numbers and underscores.");
    if (db.templates.some((t) => t.name === data.name && t.language === data.language && t.id !== id)) {
      throw new Error("A template with this name and language already exists.");
    }
    if (id) {
      const existing = find(id);
      if (existing.status === "pending" || existing.status === "approved") {
        throw new Error("Submitted templates can't be edited. Duplicate it to make changes.");
      }
      const updated = { ...existing, ...data, status: "draft" as const, rejectionReason: null, updatedAt: now() };
      db.templates = db.templates.map((t) => (t.id === id ? updated : t));
      return structuredClone(updated);
    }
    const template: MessageTemplate = { ...data, id: newId("tp"), status: "draft", rejectionReason: null, submittedAt: null, updatedAt: now() };
    db.templates = [template, ...db.templates];
    return structuredClone(template);
  },

  async submit(actor: Actor, input: TemplateInput, id?: string): Promise<MessageTemplate> {
    const errors = validateTemplate(clean(input));
    if (errors.length) throw new Error(errors[0]);
    const saved = await templatesService.saveDraft(actor, input, id);
    const submitted = { ...saved, status: "pending" as const, submittedAt: now(), updatedAt: now() };
    db.templates = db.templates.map((t) => (t.id === saved.id ? submitted : t));
    recordAudit(actor, "templates", `submitted template ${saved.name} to Meta`);
    return structuredClone(submitted);
  },

  async duplicate(actor: Actor, id: string): Promise<MessageTemplate> {
    await delay();
    requirePermission(actor, "templates:manage");
    const source = find(id);
    let name = `${source.name}_copy`;
    while (db.templates.some((t) => t.name === name && t.language === source.language)) name += "_1";
    const copy: MessageTemplate = { ...structuredClone(source), id: newId("tp"), name, status: "draft", rejectionReason: null, submittedAt: null, updatedAt: now() };
    db.templates = [copy, ...db.templates];
    return structuredClone(copy);
  },

  /**
   * Copies a general library starter as a draft. Creates any custom field its
   * variables need (e.g. "Reference number") so it works with real contact data.
   */
  async copyFromLibrary(actor: Actor, starter: LibraryTemplate): Promise<MessageTemplate> {
    await delay();
    requirePermission(actor, "templates:manage");
    const account = db.accounts.find((a) => a.isDefault) ?? db.accounts[0];
    for (const v of starter.variables) {
      if (!v.source.startsWith("field.")) continue;
      const key = v.source.slice(6);
      if (db.customFields.some((f) => f.key === key)) continue;
      requireQuota(db.customFields.length, currentPlan().limits.customFields, "custom fields");
      db.customFields = [...db.customFields, { id: newId("f"), key, label: v.label, type: "text" }];
    }
    let name = starter.name;
    while (db.templates.some((t) => t.name === name && t.language === "en")) name += "_1";
    const input = clean({
      name,
      language: "en",
      category: starter.category,
      accountId: account?.id ?? "",
      headerFormat: starter.headerFormat,
      header: starter.header,
      headerMediaName: starter.headerMediaName,
      body: starter.body,
      footer: starter.footer,
      buttons: structuredClone(starter.buttons),
      variables: structuredClone(starter.variables),
      auth: starter.auth ? structuredClone(starter.auth) : null,
    });
    const template: MessageTemplate = {
      ...input,
      id: newId("tp"),
      status: "draft",
      rejectionReason: null,
      submittedAt: null,
      updatedAt: now(),
    };
    db.templates = [template, ...db.templates];
    return structuredClone(template);
  },

  async remove(actor: Actor, id: string): Promise<void> {
    await delay();
    requirePermission(actor, "templates:manage");
    if (db.campaigns.some((c) => c.templateId === id && (c.status === "scheduled" || c.status === "processing"))) {
      throw new Error("A scheduled or sending campaign uses this template.");
    }
    const t = find(id);
    db.templates = db.templates.filter((x) => x.id !== id);
    recordAudit(actor, "templates", `deleted template ${t.name}`);
  },

  /**
   * Demo stand-in for Meta's template status webhook / GET message_templates.
   * Templates pending for 10+ seconds are approved, unless the body looks
   * promotional while categorised as Utility (a common real rejection).
   */
  async syncStatus(actor: Actor): Promise<number> {
    await delay(600);
    requirePermission(actor, "templates:view");
    let changed = 0;
    db.templates = db.templates.map((t) => {
      if (t.status !== "pending" || !t.submittedAt || Date.now() - new Date(t.submittedAt).getTime() < 10_000) return t;
      changed++;
      const promotional = t.category === "utility" && /(offer|sale|discount|% off)/i.test(t.body);
      return promotional
        ? { ...t, status: "rejected", rejectionReason: "Promotional content submitted as Utility. Resubmit under the Marketing category.", updatedAt: now() }
        : { ...t, status: "approved", updatedAt: now() };
    });
    return changed;
  },
};
