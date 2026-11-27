import { useEffect, useState } from "react";
import { Link, Navigate, Outlet, useLocation, useNavigate } from "react-router";
import { Sidebar } from "../components/layout/Sidebar";
import { navigation } from "../config/navigation";
import { useSession } from "../context/SessionContext";
import { authService, myMemberships } from "../services/authService";
import { notificationsService } from "../services/notificationsService";
import { DEMO_ORG_ID, db, selectTenant } from "../services/store";
import { ROLE_LABELS, ROLES, type Role } from "../types/roles";

/** Shell for the Business Admin panel: sidebar, subscription banner, page outlet. */
export function AdminLayout() {
  const { session, previewRole, signInOrg, signOut } = useSession();
  const navigate = useNavigate();
  const location = useLocation();
  const [, setTick] = useState(0);

  // Refresh sidebar badges and banners after navigation.
  useEffect(() => setTick((t) => t + 1), [location.pathname]);

  if (session?.kind !== "org") return <Navigate to="/login" replace state={{ from: location.pathname }} />;
  const { actor } = session;
  // Keep the active tenant in step with the session (another tab or the invite page may have switched it).
  selectTenant(session.orgId);
  const memberships = myMemberships(actor);
  const menuItems = navigation[actor.role];
  const unread = notificationsService.unreadCount(actor);
  const status = db.subscription.status;

  function switchOrg(orgId: string) {
    const m = memberships.find((x) => x.orgId === orgId);
    if (!m) return;
    signInOrg(m.orgId, m.actor);
    navigate("/app");
  }

  function switchRole(role: Role) {
    previewRole(role);
    const items = navigation[role];
    if (!items.some((i) => i.path === location.pathname)) navigate(items[0].path);
  }

  return (
    <div className="app">
      <a className="skip-link" href="#main">
        Skip to content
      </a>
      <Sidebar
        menuItems={menuItems}
        userName={actor.name}
        userCaption={`${ROLE_LABELS[actor.role]} · ${authService.orgName()}`}
        badges={unread ? { "/app/notifications": unread } : {}}
        onSignOut={() => {
          signOut();
          navigate("/login");
        }}
        top={
          <>
            {memberships.length > 1 && (
              <>
                <label className="section-label" htmlFor="org-select">
                  Business
                </label>
                <select className="workspace-select" id="org-select" value={session.orgId} onChange={(e) => switchOrg(e.target.value)}>
                  {memberships.map((m) => (
                    <option key={m.orgId} value={m.orgId}>
                      {m.orgName}
                    </option>
                  ))}
                </select>
              </>
            )}
            {session.orgId === DEMO_ORG_ID && (
              <>
                <label className="section-label" htmlFor="role-select">
                  Demo · preview as role
                </label>
                <select className="workspace-select" id="role-select" value={actor.role} onChange={(e) => switchRole(e.target.value as Role)}>
                  {ROLES.map((role) => (
                    <option key={role} value={role}>
                      {ROLE_LABELS[role]}
                    </option>
                  ))}
                </select>
              </>
            )}
          </>
        }
      />
      <main className="main" id="main">
        {(status === "past_due" || status === "suspended" || status === "trial") && (
          <div className={`banner banner-${status === "trial" ? "info" : "danger"}`} role="status">
            {status === "trial" && (
              <>
                You're on a free trial
                {db.subscription.trialEndsAt && ` until ${new Date(db.subscription.trialEndsAt).toLocaleDateString()}`}.{" "}
              </>
            )}
            {status === "past_due" && "Your last payment failed. Update your payment method to avoid suspension. "}
            {status === "suspended" && "Your subscription is suspended. Campaign sending is paused. "}
            {menuItems.some((i) => i.path === "/app/billing") && <Link to="/app/billing">View billing</Link>}
          </div>
        )}
        <Outlet />
      </main>
    </div>
  );
}
