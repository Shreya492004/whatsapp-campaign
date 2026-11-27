import type { Role } from "../types/roles";
import type { Actor, Member } from "../types/team";
import { normalizeEmail } from "../utils/format";
import { delay, newId, now } from "./serviceUtils";
import { DEMO_ORG_ID, allTenants, createTenant, db, platform, saveNow, tenantById } from "./store";

/**
 * DEMO AUTH ONLY. No password is checked or stored. The real API must hash
 * passwords, issue short-lived JWT access tokens with rotating refresh
 * tokens, rate-limit attempts and verify email (plan §12).
 */

export const STAFF_DEMO_EMAIL = "staff@zenvora.app";

/** Fixed identities in the demo business, one per role, for the role switcher and login shortcuts. */
const DEMO_MEMBER_IDS: Record<Role, string> = { owner: "m1", admin: "m2", marketer: "m3", agent: "m4", viewer: "m5" };

/** One person's access to one business. A user may have several (plan §6.1). */
export interface Membership {
  orgId: string;
  orgName: string;
  actor: Actor;
  active: boolean;
}

export type LoginResult =
  | { kind: "org"; orgId: string; actor: Actor }
  | { kind: "choose"; memberships: Membership[] }
  | { kind: "staff"; name: string };

function toActor(m: Member): Actor {
  return { id: m.id, name: m.name, role: m.role };
}

/** Every business where this email is a member. */
export function membershipsFor(email: string): Membership[] {
  const normalized = normalizeEmail(email);
  return allTenants().flatMap((t) => {
    const m = t.members.find((x) => x.email === normalized);
    return m ? [{ orgId: t.id, orgName: t.business.name, actor: toActor(m), active: m.status === "active" }] : [];
  });
}

/** Memberships of the signed-in member (looked up by their email in the active business). */
export function myMemberships(actor: Actor): Membership[] {
  const email = db.members.find((m) => m.id === actor.id)?.email;
  return email ? membershipsFor(email).filter((m) => m.active) : [];
}

export function demoActorFor(role: Role): Actor {
  const member = tenantById(DEMO_ORG_ID)?.members.find((m) => m.id === DEMO_MEMBER_IDS[role]);
  return { id: DEMO_MEMBER_IDS[role], name: member?.name ?? role, role };
}

export function demoEmails(): { role: Role; email: string; name: string; active: boolean }[] {
  const demo = tenantById(DEMO_ORG_ID);
  return (Object.keys(DEMO_MEMBER_IDS) as Role[]).flatMap((role) => {
    const m = demo?.members.find((x) => x.id === DEMO_MEMBER_IDS[role]);
    return m ? [{ role, email: m.email, name: m.name, active: m.status === "active" }] : [];
  });
}

function touchLogin(orgId: string, memberId: string) {
  const tenant = tenantById(orgId);
  if (tenant) tenant.members = tenant.members.map((m) => (m.id === memberId ? { ...m, lastLoginAt: now() } : m));
}

export const authService = {
  async login(email: string, password: string): Promise<LoginResult> {
    await delay(400);
    const normalized = normalizeEmail(email);
    if (!normalized || !password) throw new Error("Enter your email and password.");
    if (normalized === STAFF_DEMO_EMAIL) return { kind: "staff", name: "Platform Admin" };
    const all = membershipsFor(normalized);
    if (all.length === 0) throw new Error("Email or password is incorrect.");
    const active = all.filter((m) => m.active);
    if (active.length === 0) throw new Error("Your access to this organization was deactivated. Contact your admin.");
    if (active.length > 1) return { kind: "choose", memberships: active };
    touchLogin(active[0].orgId, active[0].actor.id);
    return { kind: "org", orgId: active[0].orgId, actor: active[0].actor };
  },

  /** Records the login once the user picks a business from several. */
  chooseOrg(membership: Membership) {
    touchLogin(membership.orgId, membership.actor.id);
  },

  /**
   * Registration creates a new, empty organization and its Owner membership,
   * on a free trial (plan §11). Each business gets its own isolated workspace.
   */
  async register(input: { businessName: string; ownerName: string; email: string; phone: string; timezone: string }): Promise<{ orgId: string; actor: Actor }> {
    await delay(500);
    if (!platform.flags.find((f) => f.key === "new_signups")?.enabled) {
      throw new Error("New sign-ups are paused right now. Please try again later or contact sales.");
    }
    const email = normalizeEmail(input.email);
    if (membershipsFor(email).length > 0) {
      throw new Error("An account with this email already exists. Log in instead.");
    }
    const owner: Member = {
      id: newId("m"),
      name: input.ownerName.trim(),
      email,
      role: "owner",
      status: "active",
      joinedAt: now(),
      lastLoginAt: now(),
    };
    const tenant = createTenant({
      id: newId("org"),
      businessName: input.businessName.trim(),
      email,
      phone: input.phone.trim(),
      timezone: input.timezone,
      owner,
    });
    saveNow();
    return { orgId: tenant.id, actor: toActor(owner) };
  },

  orgName(): string {
    return db.business.name;
  },
};
