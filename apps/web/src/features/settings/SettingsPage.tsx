import { useState } from "react";
import { PageHeader } from "../../components/common/PageHeader";
import { Tabs, type TabItem } from "../../components/common/Tabs";
import { hasPermission } from "../../config/permissions";
import type { Actor } from "../../types/team";
import { ActivityLogTab } from "./components/ActivityLogTab";
import { BusinessProfileTab } from "./components/BusinessProfileTab";
import { NotificationPrefsTab } from "./components/NotificationPrefsTab";
import { PersonalProfileTab } from "./components/PersonalProfileTab";
import { PreferencesTab } from "./components/PreferencesTab";
import { SecurityTab } from "./components/SecurityTab";
import "./settings.css";

type TabId = "business" | "profile" | "preferences" | "security" | "notifications" | "activity";

/** /app/settings for admins; /app/profile ("My Profile") for every role. */
export function SettingsPage({ actor, mode = "settings" }: { actor: Actor; mode?: "settings" | "profile" }) {
  const canBusiness = mode === "settings" && hasPermission(actor.role, "settings:business");
  const canAudit = mode === "settings" && hasPermission(actor.role, "settings:audit");
  const tabs: TabItem<TabId>[] = [
    ...(canBusiness ? [{ id: "business" as const, label: "Business profile" }] : []),
    { id: "profile", label: "My profile" },
    { id: "preferences", label: "Preferences" },
    { id: "security", label: "Security" },
    { id: "notifications", label: "Notifications" },
    ...(canAudit ? [{ id: "activity" as const, label: "Activity logs" }] : []),
  ];
  const [tab, setTab] = useState<TabId>(tabs[0].id);
  const title = mode === "profile" ? "My Profile" : "Settings";

  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Workspace", title]} title={title} description={mode === "profile" ? "Your personal details, preferences and sign-in security." : "Organization profile, your account and activity logs."} />
      <Tabs label={`${title} sections`} tabs={tabs} active={tab} onChange={setTab} />
      <section className="tab-panel" role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`}>
        {tab === "business" && <BusinessProfileTab actor={actor} />}
        {tab === "profile" && <PersonalProfileTab actor={actor} />}
        {tab === "preferences" && <PreferencesTab actor={actor} />}
        {tab === "security" && <SecurityTab actor={actor} />}
        {tab === "notifications" && <NotificationPrefsTab actor={actor} />}
        {tab === "activity" && <ActivityLogTab actor={actor} />}
      </section>
    </div>
  );
}
