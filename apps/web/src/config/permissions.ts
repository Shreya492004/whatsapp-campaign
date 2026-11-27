import type { Role } from "../types/roles";
import type { Actor, Member } from "../types/team";

/**
 * Frontend copy of the role permission matrix. It only decides what the UI
 * shows; the backend must enforce the same rules on every request (plan §7.5).
 */
export type Permission =
  | "dashboard:view"
  | "team:view"
  | "team:invite"
  | "team:manage"
  | "team:audit"
  | "whatsapp:view"
  | "whatsapp:connect"
  | "whatsapp:disconnect"
  | "contacts:view"
  | "contacts:manage"
  | "contacts:export"
  | "templates:view"
  | "templates:manage"
  | "campaigns:view"
  | "campaigns:manage"
  | "inbox:view"
  | "inbox:all"
  | "inbox:reply"
  | "automation:view"
  | "automation:manage"
  | "analytics:view"
  | "billing:view"
  | "billing:manage"
  | "settings:business"
  | "settings:audit";

const all: Permission[] = [
  "dashboard:view",
  "team:view",
  "team:invite",
  "team:manage",
  "team:audit",
  "whatsapp:view",
  "whatsapp:connect",
  "whatsapp:disconnect",
  "contacts:view",
  "contacts:manage",
  "contacts:export",
  "templates:view",
  "templates:manage",
  "campaigns:view",
  "campaigns:manage",
  "inbox:view",
  "inbox:all",
  "inbox:reply",
  "automation:view",
  "automation:manage",
  "analytics:view",
  "billing:view",
  "billing:manage",
  "settings:business",
  "settings:audit",
];

const rolePermissions: Record<Role, readonly Permission[]> = {
  owner: all,
  // Admin runs daily operations. Disconnecting a number and paying/changing
  // the plan stay with the Owner.
  admin: all.filter((p) => p !== "whatsapp:disconnect" && p !== "billing:manage"),
  marketer: [
    "dashboard:view",
    "contacts:view",
    "contacts:manage",
    "contacts:export",
    "templates:view",
    "templates:manage",
    "campaigns:view",
    "campaigns:manage",
    "analytics:view",
  ],
  agent: ["dashboard:view", "inbox:view", "inbox:reply", "contacts:view"],
  viewer: ["dashboard:view", "contacts:view", "templates:view", "campaigns:view", "analytics:view"],
};

export function hasPermission(role: Role, permission: Permission): boolean {
  return rolePermissions[role].includes(permission);
}

/** Roles an actor may invite or assign. Ownership transfer is a separate flow. */
export function assignableRoles(actorRole: Role): Role[] {
  switch (actorRole) {
    case "owner":
      return ["admin", "marketer", "agent", "viewer"];
    case "admin":
      return ["marketer", "agent", "viewer"];
    default:
      return [];
  }
}

/** Whether the actor may change role, deactivate or remove this member. */
export function canManageMember(actor: Actor, target: Member): boolean {
  return (
    hasPermission(actor.role, "team:manage") &&
    actor.id !== target.id &&
    assignableRoles(actor.role).includes(target.role)
  );
}

/** Short reason shown when a row has no actions. */
export function manageBlockedReason(actor: Actor, target: Member): string {
  if (actor.id === target.id) return "This is you";
  if (target.role === "owner") return "Owner can't be changed";
  if (target.role === "admin" && actor.role === "admin") return "Only the owner manages admins";
  return "No permission";
}
