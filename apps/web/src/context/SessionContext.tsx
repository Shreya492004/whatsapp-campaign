import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";
import { demoActorFor } from "../services/authService";
import { DEMO_ORG_ID, saveNow, selectTenant } from "../services/store";
import type { Role } from "../types/roles";
import type { Actor } from "../types/team";

export type Session = { kind: "org"; orgId: string; actor: Actor } | { kind: "staff"; name: string } | null;

interface SessionContextValue {
  session: Session;
  /** Signs in to one business and makes it the active tenant. */
  signInOrg: (orgId: string, actor: Actor) => void;
  signInStaff: (name: string) => void;
  /** Demo only: switch to the built-in identity for another role in the demo business. */
  previewRole: (role: Role) => void;
  signOut: () => void;
}

const SessionContext = createContext<SessionContextValue | null>(null);
const STORAGE_KEY = "zenvora.session";

function loadSession(): Session {
  try {
    const raw = sessionStorage.getItem(STORAGE_KEY);
    const session = raw ? (JSON.parse(raw) as Session) : null;
    // Drop a saved session whose business no longer exists (e.g. after a demo reset).
    if (session?.kind === "org" && !selectTenant(session.orgId)) return null;
    return session;
  } catch {
    return null;
  }
}

export function SessionProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<Session>(loadSession);

  const persist = useCallback((next: Session) => {
    if (next?.kind === "org") selectTenant(next.orgId);
    setSession(next);
    if (next) sessionStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    else sessionStorage.removeItem(STORAGE_KEY);
    saveNow();
  }, []);

  const value = useMemo<SessionContextValue>(
    () => ({
      session,
      signInOrg: (orgId, actor) => persist({ kind: "org", orgId, actor }),
      signInStaff: (name) => persist({ kind: "staff", name }),
      previewRole: (role) => persist({ kind: "org", orgId: DEMO_ORG_ID, actor: demoActorFor(role) }),
      signOut: () => persist(null),
    }),
    [session, persist],
  );

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}

export function useSession(): SessionContextValue {
  const ctx = useContext(SessionContext);
  if (!ctx) throw new Error("useSession must be used inside SessionProvider");
  return ctx;
}

/** The signed-in organization member. Only call inside org routes. */
export function useActor(): Actor {
  const { session } = useSession();
  if (session?.kind !== "org") throw new Error("No organization session");
  return session.actor;
}
