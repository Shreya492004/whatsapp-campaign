export type Role = "owner" | "admin" | "marketer" | "agent" | "viewer";

export const ROLES: readonly Role[] = ["owner", "admin", "marketer", "agent", "viewer"];

export const ROLE_LABELS: Record<Role, string> = {
  owner: "Owner",
  admin: "Admin",
  marketer: "Marketer",
  agent: "Agent",
  viewer: "Viewer",
};

export const ROLE_DESCRIPTIONS: Record<Role, string> = {
  owner: "Full control of the organization, billing and ownership. Manages every member.",
  admin: "Runs day-to-day operations and invites Marketers, Agents and Viewers.",
  marketer: "Manages contacts, templates and campaigns.",
  agent: "Handles conversations assigned to them in the Team Inbox.",
  viewer: "Read-only access to permitted data and reports.",
};
