import type { Workflow, WorkflowRun } from "../types/automation";
import type { Invoice, Subscription } from "../types/billing";
import type { AppNotification, BusinessProfile, NotificationPrefs, UserSession } from "../types/settings";
import type { AuditEntry } from "../types/team";
import { DAY, HOUR, MINUTE, ago, fromNow } from "../utils/time";

export const seedWorkflows: Workflow[] = [
  {
    id: "wf1",
    name: "Welcome new customers",
    type: "welcome",
    enabled: true,
    config: { message: "Hi! Thanks for contacting Demo Company. Our team will reply shortly." },
    createdAt: ago(120 * DAY),
    updatedAt: ago(30 * DAY),
    runs: 214,
    lastRunAt: ago(62 * MINUTE),
  },
  {
    id: "wf2",
    name: "Pricing keyword reply",
    type: "keyword",
    enabled: true,
    config: { keywords: "price, pricing, cost", reply: "Prices depend on quantity and options. Tell us what you need and we'll send a quote." },
    createdAt: ago(90 * DAY),
    updatedAt: ago(90 * DAY),
    runs: 87,
    lastRunAt: ago(5 * HOUR),
  },
  {
    id: "wf3",
    name: "After-hours reply",
    type: "business_hours",
    enabled: true,
    config: { days: "Mon–Sat", start: "09:30", end: "19:00", awayMessage: "We're closed right now. We'll reply when we open at 9:30 AM." },
    createdAt: ago(90 * DAY),
    updatedAt: ago(10 * DAY),
    runs: 133,
    lastRunAt: ago(14 * HOUR),
  },
  {
    id: "wf4",
    name: "Round-robin assignment",
    type: "assign",
    enabled: false,
    config: { strategy: "round_robin", agentId: "" },
    createdAt: ago(15 * DAY),
    updatedAt: ago(15 * DAY),
    runs: 0,
    lastRunAt: null,
  },
];

export const seedWorkflowRuns: WorkflowRun[] = [
  { id: "r1", workflowId: "wf1", workflowName: "Welcome new customers", at: ago(62 * MINUTE), contactName: "Ananya Iyer", result: "success", detail: "Welcome message sent." },
  { id: "r2", workflowId: "wf2", workflowName: "Pricing keyword reply", at: ago(5 * HOUR), contactName: "Ananya Iyer", result: "success", detail: "Matched keyword \"price\"." },
  { id: "r3", workflowId: "wf1", workflowName: "Welcome new customers", at: ago(8 * HOUR), contactName: "Vikram Singh", result: "skipped", detail: "Contact has opted out of messages." },
  { id: "r4", workflowId: "wf3", workflowName: "After-hours reply", at: ago(14 * HOUR), contactName: "Pooja Desai", result: "success", detail: "Away message sent outside business hours." },
  { id: "r5", workflowId: "wf2", workflowName: "Pricing keyword reply", at: ago(30 * HOUR), contactName: "Rahul Verma", result: "skipped", detail: "Already replied to this contact in the last 24 hours (loop prevention)." },
  { id: "r6", workflowId: "wf1", workflowName: "Welcome new customers", at: ago(2 * DAY), contactName: "Isha Patel", result: "failed", detail: "Meta rejected the message: number not on WhatsApp." },
];

export const seedSubscription: Subscription = {
  planId: "growth",
  status: "active",
  cycle: "monthly",
  currentPeriodEnd: fromNow(12 * DAY),
  cancelAtPeriodEnd: false,
  trialEndsAt: null,
};

export const seedInvoices: Invoice[] = Array.from({ length: 6 }, (_, i) => ({
  id: `inv${i + 1}`,
  number: `ZEN-2026-${String(1040 + 6 - i).padStart(4, "0")}`,
  date: ago((18 + i * 30) * DAY),
  description: "Growth plan · monthly",
  amount: 3999,
  status: i === 2 ? ("failed" as const) : ("paid" as const),
}));

export const seedBusinessProfile: BusinessProfile = {
  name: "Demo Company",
  logoDataUrl: null,
  email: "hello@demo-company.example",
  phone: "+91 98765 43210",
  address: "4th Floor, Example Tower, Bandra Kurla Complex, Mumbai 400051",
  timezone: "Asia/Kolkata",
};

export const seedSessions: UserSession[] = [
  { id: "ss1", device: "Chrome on Windows", location: "Mumbai, IN", lastActiveAt: ago(1 * MINUTE), current: true },
  { id: "ss2", device: "Safari on iPhone", location: "Mumbai, IN", lastActiveAt: ago(3 * HOUR), current: false },
  { id: "ss3", device: "Edge on Windows", location: "Pune, IN", lastActiveAt: ago(6 * DAY), current: false },
];

export const defaultNotificationPrefs: NotificationPrefs = {
  campaign: { inApp: true, email: true },
  failed_messages: { inApp: true, email: true },
  invitation: { inApp: true, email: false },
  billing: { inApp: true, email: true },
  system: { inApp: true, email: false },
};

export const seedNotifications: AppNotification[] = [
  { id: "nt1", kind: "campaign", title: "Campaign completed", body: "\"Newsletter: new arrivals\" finished sending.", at: ago(4 * DAY - HOUR), link: "/app/campaigns/cp4", readBy: [] },
  { id: "nt2", kind: "failed_messages", title: "Some messages failed", body: "A few messages in \"Early access for returning customers\" couldn't be delivered.", at: ago(12 * DAY), link: "/app/campaigns/cp3", readBy: ["00000000-0000-4000-8000-000000020001"] },
  { id: "nt3", kind: "system", title: "WhatsApp number needs attention", body: "Demo Support lost its connection to Meta. Reconnect it to keep sending.", at: ago(3 * DAY), link: "/app/whatsapp", readBy: [] },
  { id: "nt4", kind: "billing", title: "Payment failed, then recovered", body: "Your August payment failed and was retried successfully.", at: ago(78 * DAY), link: "/app/billing", readBy: ["00000000-0000-4000-8000-000000020001", "00000000-0000-4000-8000-000000020002"] },
  { id: "nt5", kind: "invitation", title: "Invitation expired", body: "The invitation to meera@zenvora-demo.com expired before it was accepted.", at: ago(3 * DAY), link: "/app/team", readBy: [] },
];

export const seedAudit: AuditEntry[] = [
  { id: "au5", actor: "Arjun Mehta", action: "scheduled campaign \"Weekend offer reminder\"", resource: "campaigns", at: ago(1 * DAY) },
  { id: "au4", actor: "Arjun Mehta", action: "submitted template payment_reminder to Meta", resource: "templates", at: ago(5 * HOUR) },
  { id: "au3", actor: "System", action: "lost access to Demo Support (Meta error 190)", resource: "whatsapp", at: ago(3 * DAY) },
  { id: "au2", actor: "Priya Shah", action: "invited meera@zenvora-demo.com as Agent", resource: "team", at: ago(10 * DAY) },
  { id: "au1", actor: "Taylor Morgan", action: "deactivated Daniel Kim", resource: "team", at: ago(14 * DAY) },
  { id: "au0", actor: "Priya Shah", action: "connected Demo Support (+91 91234 56780)", resource: "whatsapp", at: ago(90 * DAY) },
];
