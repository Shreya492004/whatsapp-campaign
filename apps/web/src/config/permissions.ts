import permissionMatrix from "../../../../shared/permissions.json";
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
  | "replies:manage"
  | "automation:view"
  | "automation:manage"
  | "analytics:view"
  | "billing:view"
  | "billing:manage"
  | "settings:business"
  | "settings:audit";

/**
 * The matrix itself lives in shared/permissions.json, which the API enforces
 * too. Admin runs daily operations; disconnecting a number and paying or
 * changing the plan stay with the Owner.
 */
const matrix = permissionMatrix as {
  permissions: Permission[];
  roles: Record<Role, Permission[]>;
  assignableRoles: Record<Role, Role[]>;
};

export function hasPermission(role: Role, permission: Permission): boolean {
  return matrix.roles[role].includes(permission);
}

/** Roles an actor may invite or assign. Ownership transfer is a separate flow. */
export function assignableRoles(actorRole: Role): Role[] {
  return [...matrix.assignableRoles[actorRole]];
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
