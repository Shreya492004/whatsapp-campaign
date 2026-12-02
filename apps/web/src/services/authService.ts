import { seedMembers } from "../data/mockTeam";
import type { Role } from "../types/roles";
import type { Actor } from "../types/team";
import { api, getActiveOrg, setAccessToken } from "./apiClient";

/**
 * /api/v1/auth. Passwords are checked by the API; the access token stays in
 * memory and the refresh token in an httpOnly cookie (see apiClient.ts).
 * Super Admin (staff@zenvora.app) stays on the local mock for now.
 */

/** The seeded Demo Company (`npm run db:seed`). */
export const DEMO_ORG_ID = "00000000-0000-4000-8000-000000000001";

export const STAFF_DEMO_EMAIL = "staff@zenvora.app";

/**
 * Password of the seeded Demo Company accounts (`npm run db:seed`). Shown on
 * the login page in development builds only.
 */
export const DEMO_PASSWORD: string | null = import.meta.env.DEV ? (import.meta.env.VITE_DEMO_PASSWORD ?? "zenvora-demo-2026") : null;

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

type LoginResponse = { accessToken: string; expiresIn: number } & Exclude<LoginResult, { kind: "staff" }>;

interface MeResponse {
  user: { id: string; name: string; email: string };
  memberships: Membership[];
}

/** The signed-in user's active memberships, for the sidebar's business switcher. */
let membershipCache: Membership[] = [];

/** Memberships of the signed-in member (active ones). */
export function myMemberships(_actor: Actor): Membership[] {
  return membershipCache.filter((m) => m.active);
}

/** The seeded demo accounts, one per role, for the login page shortcuts. */
export function demoEmails(): { role: Role; email: string; name: string; active: boolean }[] {
  return seedMembers.map((m) => ({ role: m.role, email: m.email, name: m.name, active: m.status === "active" }));
}

export function demoEmailFor(role: Role): string | null {
  return seedMembers.find((m) => m.role === role)?.email ?? null;
}

export const authService = {
  async login(email: string, password: string): Promise<LoginResult> {
    if (email.trim().toLowerCase() === STAFF_DEMO_EMAIL) {
      if (!password) throw new Error("Enter your email and password.");
      return { kind: "staff", name: "Platform Admin" };
    }
    const res = await api.post<LoginResponse>("/auth/login", { email, password }, { org: false, retryOn401: false });
    setAccessToken(res.accessToken);
    if (res.kind === "choose") {
      membershipCache = res.memberships;
      return { kind: "choose", memberships: res.memberships };
    }
    await authService.loadMemberships();
    return { kind: "org", orgId: res.orgId, actor: res.actor };
  },

  /** Records the login once the user picks a business from several. */
  async chooseOrg(membership: Membership): Promise<void> {
    await api.post("/auth/choose-org", { orgId: membership.orgId }, { org: false });
  },

  /**
   * Registration creates a new, empty organization and its Owner membership,
   * on a free trial (plan §11). Each business gets its own isolated workspace.
   */
  async register(input: { businessName: string; ownerName: string; email: string; phone: string; timezone: string; password: string }): Promise<{ orgId: string; actor: Actor }> {
    const res = await api.post<{ accessToken: string; orgId: string; actor: Actor }>("/auth/register", input, { org: false, retryOn401: false });
    setAccessToken(res.accessToken);
    membershipCache = [{ orgId: res.orgId, orgName: input.businessName.trim(), actor: res.actor, active: true }];
    return { orgId: res.orgId, actor: res.actor };
  },

  /** Reloads the signed-in user's businesses (GET /auth/me). */
  async loadMemberships(): Promise<Membership[]> {
    const me = await api.get<MeResponse>("/auth/me", { org: false });
    membershipCache = me.memberships;
    return me.memberships;
  },

  async logout(): Promise<void> {
    try {
      await api.post("/auth/logout", {}, { org: false, retryOn401: false });
    } finally {
      setAccessToken(null);
      membershipCache = [];
    }
  },

  orgName(): string {
    const orgId = getActiveOrg();
    return membershipCache.find((m) => m.orgId === orgId)?.orgName ?? "";
  },
};
