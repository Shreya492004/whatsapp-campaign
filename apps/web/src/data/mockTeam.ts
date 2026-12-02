import type { Role } from "../types/roles";
import type { Actor, Invitation, Member } from "../types/team";

const DAY = 86_400_000;
const HOUR = 3_600_000;
const ago = (ms: number) => new Date(Date.now() - ms).toISOString();

export const seedMembers: Member[] = [
  {
    id: "00000000-0000-4000-8000-000000020001",
    name: "Taylor Morgan",
    email: "taylor@zenvora-demo.com",
    role: "owner",
    status: "active",
    joinedAt: ago(270 * DAY),
    lastLoginAt: ago(1 * HOUR),
  },
  {
    id: "00000000-0000-4000-8000-000000020002",
    name: "Priya Shah",
    email: "priya@zenvora-demo.com",
    role: "admin",
    status: "active",
    joinedAt: ago(190 * DAY),
    lastLoginAt: ago(5 * HOUR),
  },
  {
    id: "00000000-0000-4000-8000-000000020003",
    name: "Arjun Mehta",
    email: "arjun@zenvora-demo.com",
    role: "marketer",
    status: "active",
    joinedAt: ago(120 * DAY),
    lastLoginAt: ago(2 * DAY),
  },
  {
    id: "00000000-0000-4000-8000-000000020004",
    name: "Sofia Alvarez",
    email: "sofia@zenvora-demo.com",
    role: "agent",
    status: "active",
    joinedAt: ago(60 * DAY),
    lastLoginAt: ago(30 * 60_000),
  },
  {
    id: "00000000-0000-4000-8000-000000020005",
    name: "Daniel Kim",
    email: "daniel@zenvora-demo.com",
    role: "viewer",
    status: "deactivated",
    joinedAt: ago(45 * DAY),
    lastLoginAt: ago(21 * DAY),
  },
];

export const seedInvitations: Invitation[] = [
  {
    id: "i1",
    email: "meera@zenvora-demo.com",
    role: "agent",
    invitedBy: "Priya Shah",
    sentAt: ago(10 * DAY),
    expiresAt: ago(3 * DAY),
    status: "pending",
  },
];


/** One demo identity per role, used by the sidebar role switcher. */
export const demoActors: Record<Role, Actor> = {
  owner: { id: "00000000-0000-4000-8000-000000020001", name: "Taylor Morgan", role: "owner" },
  admin: { id: "00000000-0000-4000-8000-000000020002", name: "Priya Shah", role: "admin" },
  marketer: { id: "00000000-0000-4000-8000-000000020003", name: "Arjun Mehta", role: "marketer" },
  agent: { id: "00000000-0000-4000-8000-000000020004", name: "Sofia Alvarez", role: "agent" },
  viewer: { id: "00000000-0000-4000-8000-000000020005", name: "Daniel Kim", role: "viewer" },
};
