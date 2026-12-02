import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { setActiveOrg, setSessionEndedHandler } from "../services/apiClient";
import { DEMO_PASSWORD, authService, demoEmailFor } from "../services/authService";
import type { Role } from "../types/roles";
import type { Actor } from "../types/team";

export type Session = { kind: "org"; orgId: string; actor: Actor } | { kind: "staff"; name: string } | null;

interface SessionContextValue {
  session: Session;
  /** Signs in to one business and makes it the active tenant. */
  signInOrg: (orgId: string, actor: Actor) => void;
  signInStaff: (name: string) => void;
  /** Development only: signs in as the seeded Demo Company account for another role. */
  previewRole: (role: Role) => Promise<void>;
  signOut: () => void;
}

const SessionContext = createContext<SessionContextValue | null>(null);
const STORAGE_KEY = "zenvora.session";

function activate(session: Session) {
  if (session?.kind === "org") {
    setActiveOrg(session.orgId);
  } else {
    setActiveOrg(null);
  }
}

function loadSession(): Session {
  try {
    const raw = sessionStorage.getItem(STORAGE_KEY);
    const session = raw ? (JSON.parse(raw) as Session) : null;
    // The access token is refreshed from the httpOnly cookie on the first request.
    activate(session);
    return session;
  } catch {
    return null;
  }
}

export function SessionProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<Session>(loadSession);

  const persist = useCallback((next: Session) => {
    activate(next);
    setSession(next);
    if (next) sessionStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    else sessionStorage.removeItem(STORAGE_KEY);
  }, []);

  // The API could not refresh the session (expired, revoked, signed out elsewhere).
  useEffect(() => {
    setSessionEndedHandler(() => {
      setSession((current) => {
        if (current?.kind !== "org") return current;
        sessionStorage.removeItem(STORAGE_KEY);
        setActiveOrg(null);
        return null;
      });
    });
    return () => setSessionEndedHandler(null);
  }, []);

  const value = useMemo<SessionContextValue>(
    () => ({
      session,
      signInOrg: (orgId, actor) => persist({ kind: "org", orgId, actor }),
      signInStaff: (name) => persist({ kind: "staff", name }),
      previewRole: async (role) => {
        const email = demoEmailFor(role);
        if (!DEMO_PASSWORD || !email) throw new Error("Role preview is only available in development builds.");
        const result = await authService.login(email, DEMO_PASSWORD);
        if (result.kind !== "org") throw new Error("This demo account can't be previewed.");
        persist({ kind: "org", orgId: result.orgId, actor: result.actor });
      },
      signOut: () => {
        if (session?.kind === "org") void authService.logout().catch(() => undefined);
        persist(null);
      },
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
