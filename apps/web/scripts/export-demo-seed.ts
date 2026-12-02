/**
 * Writes the web app's Demo Company sample data to apps/api/seed/demo.json,
 * which `zenvora-api seed-demo` loads. Run with `npm run seed:export` after
 * changing anything under apps/web/src/data.
 *
 * Timestamps are written as they are now; the API shifts them by the time
 * passed since `exportedAt`, so "3 hours ago" stays 3 hours ago.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { defaultRoutingSettings, seedChatbots, seedRoutingRules, seedSequences, seedTeams } from "../src/data/seedAutomation2";
import { seedCampaigns } from "../src/data/seedCampaigns";
import { seedContacts, seedCustomFields, seedSegments, seedTags } from "../src/data/seedContacts";
import { seedConversations, seedMessages, seedNotes } from "../src/data/seedInbox";
import { seedInvoices, seedNotifications, seedWorkflowRuns, seedWorkflows } from "../src/data/seedMisc";
import { defaultDefaultAction, seedKeywordActions, seedSavedReplies } from "../src/data/seedReplies";
import { seedTemplates } from "../src/data/seedTemplates";

// npm runs scripts from the repository root.
const out = resolve(process.cwd(), "apps/api/seed/demo.json");
mkdirSync(dirname(out), { recursive: true });

const data = {
  exportedAt: new Date().toISOString(),
  contacts: seedContacts,
  tags: seedTags,
  customFields: seedCustomFields,
  segments: seedSegments,
  templates: seedTemplates,
  campaigns: seedCampaigns,
  conversations: seedConversations,
  messages: seedMessages,
  notes: seedNotes,
  savedReplies: seedSavedReplies,
  keywordActions: seedKeywordActions,
  defaultAction: defaultDefaultAction,
  workflows: seedWorkflows,
  workflowRuns: seedWorkflowRuns,
  chatbots: seedChatbots,
  sequences: seedSequences,
  teams: seedTeams,
  routingRules: seedRoutingRules,
  routingSettings: defaultRoutingSettings,
  notifications: seedNotifications,
  invoices: seedInvoices,
};

writeFileSync(out, `${JSON.stringify(data, null, 2)}\n`);
console.log(`wrote ${out}`);
