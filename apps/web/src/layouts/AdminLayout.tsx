import { useEffect, useState } from "react";
import { Link, Navigate, Outlet, useLocation, useNavigate } from "react-router";
import { Sidebar } from "../components/layout/Sidebar";
import { navigation } from "../config/navigation";
import { useSession } from "../context/SessionContext";
import { hasPermission } from "../config/permissions";
import { authService, myMemberships } from "../services/authService";
import { loadOnboarding, onboardingSteps } from "../services/dashboardService";
import { notificationsService } from "../services/notificationsService";
import { DEMO_ORG_ID } from "../services/authService";
import { clearWorkspace, loadWorkspace, workspace } from "../services/workspace";
import { useToast } from "../components/common/Toast";
import { resetWhatsAppCache, whatsappService } from "../services/whatsappService";
import { resetTemplatesCache, templatesService } from "../services/templatesService";
import { billingService } from "../services/billingService";
import { chatbotService } from "../services/chatbotService";
import { repliesService, resetRepliesCache } from "../services/repliesService";
import { ROLE_LABELS, ROLES, type Role } from "../types/roles";

/** Shell for the Business Admin panel: sidebar, subscription banner, page outlet. */
export function AdminLayout() {
  const { session, previewRole, signInOrg, signOut } = useSession();
  const navigate = useNavigate();
  const location = useLocation();
  const [, setTick] = useState(0);

  const toast = useToast();
  const orgId = session?.kind === "org" ? session.orgId : null;
  const sessionActor = session?.kind === "org" ? session.actor : null;

  // Refresh sidebar badges and banners after navigation.
  useEffect(() => setTick((t) => t + 1), [location.pathname]);

  // Server data that pages read synchronously: the business switcher and
  // name (GET /auth/me) and the sending accounts for pickers.
  useEffect(() => {
    if (!orgId) return;
    resetWhatsAppCache();
    resetTemplatesCache();
    resetRepliesCache();
    clearWorkspace();
    // Each read is allowed for different roles; one refusal mustn't block the rest.
    void Promise.allSettled([
      authService.loadMemberships(),
      loadWorkspace(),
      ...(sessionActor ? [notificationsService.list(sessionActor)] : []),
      ...(sessionActor && hasPermission(sessionActor.role, "team:invite") && hasPermission(sessionActor.role, "whatsapp:connect") ? [loadOnboarding()] : []),
      whatsappService.loadSendingAccounts(),
      templatesService.loadApproved(),
      ...(sessionActor && hasPermission(sessionActor.role, "inbox:view") ? [repliesService.list(sessionActor)] : []),
      ...(sessionActor && hasPermission(sessionActor.role, "automation:view") ? [chatbotService.loadContext(sessionActor)] : []),
      ...(sessionActor && hasPermission(sessionActor.role, "billing:view") ? [billingService.snapshot(sessionActor)] : []),
    ]).then(() => setTick((t) => t + 1));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- reload when the business or role changes
  }, [orgId, sessionActor?.role]);

  if (session?.kind !== "org") return <Navigate to="/login" replace state={{ from: location.pathname }} />;
  const { actor } = session;
  const memberships = myMemberships(actor);
  const menuItems = navigation[actor.role];
  const unread = notificationsService.unreadCount(actor);
  const { subscription } = workspace();
  const status = subscription.status;
  const setup = hasPermission(actor.role, "team:invite") && hasPermission(actor.role, "whatsapp:connect") ? onboardingSteps() : null;
  const setupDone = setup?.filter((s) => s.done).length ?? 0;

  function switchOrg(orgId: string) {
    const m = memberships.find((x) => x.orgId === orgId);
    if (!m) return;
    signInOrg(m.orgId, m.actor);
    navigate("/app");
  }

  async function switchRole(role: Role) {
    try {
      await previewRole(role);
    } catch (err) {
      toast(err instanceof Error ? err.message : "Couldn't switch role.", "error");
      return;
    }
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
            {import.meta.env.DEV && session.orgId === DEMO_ORG_ID && (
              <>
                <label className="section-label" htmlFor="role-select">
                  Demo · preview as role
                </label>
                <select className="workspace-select" id="role-select" value={actor.role} onChange={(e) => void switchRole(e.target.value as Role)}>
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
                {subscription.trialEndsAt && ` until ${new Date(subscription.trialEndsAt).toLocaleDateString()}`}.{" "}
              </>
            )}
            {status === "past_due" && "Your last payment failed. Update your payment method to avoid suspension. "}
            {status === "suspended" && "Your subscription is suspended. Campaign sending is paused. "}
            {menuItems.some((i) => i.path === "/app/billing") && <Link to="/app/billing">View billing</Link>}
          </div>
        )}
        {setup && setupDone < setup.length && (
          <div className="setup-chip-bar">
            <Link className="setup-chip" to="/app" title="Open the setup checklist on the dashboard">
              <span>Setup</span>
              <span className="setup-chip-count">
                {setupDone}/{setup.length}
              </span>
              <span className="setup-chip-meter" aria-hidden="true">
                <span style={{ width: `${(setupDone / setup.length) * 100}%` }} />
              </span>
              <span className="visually-hidden">steps done. Open the setup checklist.</span>
            </Link>
          </div>
        )}
        <Outlet />
      </main>
    </div>
  );
}
