import type { IconName } from "../components/icons/Icon";
import type { Role } from "../types/roles";

export interface MenuItem {
  label: string;
  icon: IconName;
  path: string;
  badge?: string;
}

/** Business Admin sidebar order from plan §15. */
const adminNavigation: MenuItem[] = [
  { label: "Dashboard", icon: "grid", path: "/app" },
  { label: "Team Members", icon: "users", path: "/app/team" },
  { label: "WhatsApp Accounts", icon: "chat", path: "/app/whatsapp" },
  { label: "Contacts", icon: "contact", path: "/app/contacts" },
  { label: "Templates", icon: "file", path: "/app/templates" },
  { label: "Campaigns", icon: "send", path: "/app/campaigns" },
  { label: "Sequences", icon: "clock", path: "/app/sequences" },
  { label: "Team Inbox", icon: "inbox", path: "/app/inbox" },
  { label: "Saved Replies", icon: "note", path: "/app/inbox/replies" },
  { label: "Routing", icon: "users", path: "/app/routing" },
  { label: "Automation", icon: "zap", path: "/app/automation" },
  { label: "Chatbots", icon: "chat", path: "/app/chatbots" },
  { label: "Analytics & Reports", icon: "chart", path: "/app/analytics" },
  { label: "Subscription & Billing", icon: "card", path: "/app/billing" },
  { label: "Settings", icon: "settings", path: "/app/settings" },
];

export const navigation: Record<Role, MenuItem[]> = {
  owner: adminNavigation,
  admin: adminNavigation.map((item) => (item.path === "/app/billing" ? { ...item, badge: "View only" } : item)),
  marketer: [
    { label: "Marketing Dashboard", icon: "grid", path: "/app" },
    { label: "Contacts", icon: "contact", path: "/app/contacts" },
    { label: "Contact Lists", icon: "list", path: "/app/contacts/lists" },
    { label: "Tags and Segments", icon: "tag", path: "/app/contacts/tags" },
    { label: "Templates", icon: "file", path: "/app/templates" },
    { label: "Campaigns", icon: "send", path: "/app/campaigns" },
    { label: "Sequences", icon: "clock", path: "/app/sequences" },
    { label: "Campaign Analytics", icon: "chart", path: "/app/analytics" },
    { label: "My Profile", icon: "contact", path: "/app/profile" },
    { label: "Notifications", icon: "bell", path: "/app/notifications" },
  ],
  agent: [
    { label: "Agent Dashboard", icon: "grid", path: "/app" },
    { label: "My Inbox", icon: "inbox", path: "/app/inbox" },
    { label: "Assigned Conversations", icon: "chat", path: "/app/inbox/assigned" },
    { label: "Customer Details", icon: "contact", path: "/app/customers" },
    { label: "Internal Notes", icon: "note", path: "/app/inbox/notes" },
    { label: "Saved Replies", icon: "list", path: "/app/inbox/replies" },
    { label: "Conversation History", icon: "clock", path: "/app/inbox/history" },
    { label: "My Performance", icon: "trending", path: "/app/performance" },
    { label: "My Profile", icon: "contact", path: "/app/profile" },
    { label: "Notifications", icon: "bell", path: "/app/notifications" },
  ],
  viewer: [
    { label: "Dashboard", icon: "grid", path: "/app" },
    { label: "Contacts", icon: "contact", path: "/app/contacts", badge: "View only" },
    { label: "Campaigns", icon: "send", path: "/app/campaigns", badge: "View only" },
    { label: "Templates", icon: "file", path: "/app/templates", badge: "View only" },
    { label: "Analytics & Reports", icon: "chart", path: "/app/analytics", badge: "View only" },
    { label: "My Profile", icon: "contact", path: "/app/profile" },
  ],
};

export const superAdminNavigation: MenuItem[] = [
  { label: "Platform Overview", icon: "grid", path: "/super" },
  { label: "Organizations", icon: "users", path: "/super/organizations" },
  { label: "Support Access", icon: "shield", path: "/super/support" },
  { label: "Plans", icon: "list", path: "/super/plans" },
  { label: "Subscriptions", icon: "card", path: "/super/subscriptions" },
  { label: "Usage & Quotas", icon: "chart", path: "/super/usage" },
  { label: "Integration Health", icon: "zap", path: "/super/health" },
  { label: "Audit Logs", icon: "clock", path: "/super/audit" },
  { label: "Platform Settings", icon: "settings", path: "/super/settings" },
];
