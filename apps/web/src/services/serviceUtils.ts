import { hasPermission, type Permission } from "../config/permissions";
import type { PlanDefinition } from "../types/billing";
import type { Actor } from "../types/team";
import { workspace } from "./workspace";

/** Simulated network latency (Super Admin's local demo only). */
export const delay = (ms = 250) => new Promise((resolve) => setTimeout(resolve, ms));

export const newId = (prefix: string) => `${prefix}${crypto.randomUUID().slice(0, 8)}`;

export const now = () => new Date().toISOString();

/** Hides actions a role can't use; the server enforces the same rule. */
export function requirePermission(actor: Actor, permission: Permission) {
  if (!hasPermission(actor.role, permission)) {
    throw new Error("You don't have permission to do that.");
  }
}

/** The active business's plan, with its limit overrides (from /workspace). */
export function currentPlan(): PlanDefinition {
  return workspace().plan;
}

export { maskPhone } from "../utils/phone";
