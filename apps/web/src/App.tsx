import type { ComponentType } from "react";
import { BrowserRouter, Link, Route, Routes } from "react-router";
import { ToastProvider } from "./components/common/Toast";
import { SessionProvider, useActor } from "./context/SessionContext";
import { AnalyticsPage } from "./features/analytics/AnalyticsPage";
import { InviteAcceptPage } from "./features/auth/InviteAcceptPage";
import { LoginPage } from "./features/auth/LoginPage";
import { SignupPage } from "./features/auth/SignupPage";
import { AutomationPage } from "./features/automation/AutomationPage";
import { ChatbotEditorPage } from "./features/chatbots/ChatbotEditorPage";
import { ChatbotsPage } from "./features/chatbots/ChatbotsPage";
import { RoutingPage } from "./features/routing/RoutingPage";
import { SequenceEditorPage } from "./features/sequences/SequenceEditorPage";
import { SequencesPage } from "./features/sequences/SequencesPage";
import { BillingPage } from "./features/billing/BillingPage";
import { CampaignDetailPage } from "./features/campaigns/CampaignDetailPage";
import { CampaignsPage } from "./features/campaigns/CampaignsPage";
import { NewCampaignPage } from "./features/campaigns/NewCampaignPage";
import { ContactsPage } from "./features/contacts/ContactsPage";
import { DashboardPage } from "./features/dashboard/DashboardPage";
import { InboxPage } from "./features/inbox/InboxPage";
import { InternalNotesPage } from "./features/inbox/InternalNotesPage";
import { PerformancePage } from "./features/inbox/PerformancePage";
import { SavedRepliesPage } from "./features/inbox/SavedRepliesPage";
import { NotificationsPage } from "./features/notifications/NotificationsPage";
import { HomePage } from "./features/public/HomePage";
import { AboutPage, ContactPage, FaqPage, FeaturesPage, PricingPage, PrivacyPage, TermsPage, UseCasesPage } from "./features/public/InfoPages";
import { SettingsPage } from "./features/settings/SettingsPage";
import { HealthPage, PlatformAuditPage, PlatformSettingsPage } from "./features/superadmin/HealthAuditSettingsPages";
import { OrganizationsPage } from "./features/superadmin/OrganizationsPage";
import { OverviewPage } from "./features/superadmin/OverviewPage";
import { PlansPage } from "./features/superadmin/PlansPage";
import { SubscriptionsPage } from "./features/superadmin/SubscriptionsPage";
import { SupportPage } from "./features/superadmin/SupportPage";
import { UsagePage } from "./features/superadmin/UsagePage";
import { TeamMembersPage } from "./features/team-members/TeamMembersPage";
import { TemplateEditorPage } from "./features/templates/TemplateEditorPage";
import { TemplatesPage } from "./features/templates/TemplatesPage";
import { WhatsAppAccountsPage } from "./features/whatsapp-accounts/WhatsAppAccountsPage";
import { AdminLayout } from "./layouts/AdminLayout";
import { PublicLayout } from "./layouts/PublicLayout";
import { SuperAdminLayout } from "./layouts/SuperAdminLayout";
import type { Actor } from "./types/team";

/** Gives an org page the signed-in actor; remounts when the user or role changes. */
function Org<P extends { actor: Actor }>({ page: Page, ...props }: { page: ComponentType<P> } & Omit<P, "actor">) {
  const actor = useActor();
  const pageProps = { ...props, actor } as unknown as P;
  return <Page key={`${actor.id}-${actor.role}`} {...pageProps} />;
}

function NotFound() {
  return (
    <div className="not-found">
      <h1 className="hero-title">Page not found</h1>
      <p className="hero-lead">The page you're looking for doesn't exist or has moved.</p>
      <Link className="btn btn-primary btn-md" to="/">
        Go home
      </Link>
    </div>
  );
}

function App() {
  return (
    <SessionProvider>
      <ToastProvider>
        <BrowserRouter>
          <Routes>
            <Route element={<PublicLayout />}>
              <Route index element={<HomePage />} />
              <Route path="features" element={<FeaturesPage />} />
              <Route path="use-cases" element={<UseCasesPage />} />
              <Route path="pricing" element={<PricingPage />} />
              <Route path="about" element={<AboutPage />} />
              <Route path="contact" element={<ContactPage />} />
              <Route path="faq" element={<FaqPage />} />
              <Route path="privacy" element={<PrivacyPage />} />
              <Route path="terms" element={<TermsPage />} />
              <Route path="*" element={<NotFound />} />
            </Route>

            <Route path="login" element={<LoginPage />} />
            <Route path="signup" element={<SignupPage />} />
            <Route path="invite/:invitationId" element={<InviteAcceptPage />} />

            <Route path="app" element={<AdminLayout />}>
              <Route index element={<Org page={DashboardPage} />} />
              <Route path="team" element={<Org page={TeamMembersPage} />} />
              <Route path="whatsapp" element={<Org page={WhatsAppAccountsPage} />} />
              <Route path="contacts" element={<Org page={ContactsPage} tab="contacts" />} />
              <Route path="contacts/lists" element={<Org page={ContactsPage} tab="lists" />} />
              <Route path="contacts/tags" element={<Org page={ContactsPage} tab="tags" />} />
              <Route path="customers" element={<Org page={ContactsPage} tab="contacts" title="Customer Details" />} />
              <Route path="templates" element={<Org page={TemplatesPage} />} />
              <Route path="templates/new" element={<Org page={TemplateEditorPage} />} />
              <Route path="templates/:templateId" element={<Org page={TemplateEditorPage} />} />
              <Route path="campaigns" element={<Org page={CampaignsPage} />} />
              <Route path="campaigns/new" element={<Org page={NewCampaignPage} />} />
              <Route path="campaigns/:campaignId" element={<Org page={CampaignDetailPage} />} />
              <Route path="inbox" element={<Org key="inbox" page={InboxPage} view="inbox" />} />
              <Route path="inbox/assigned" element={<Org key="assigned" page={InboxPage} view="assigned" />} />
              <Route path="inbox/history" element={<Org key="history" page={InboxPage} view="history" />} />
              <Route path="inbox/notes" element={<Org page={InternalNotesPage} />} />
              <Route path="inbox/replies" element={<Org page={SavedRepliesPage} />} />
              <Route path="performance" element={<Org page={PerformancePage} />} />
              <Route path="automation" element={<Org page={AutomationPage} />} />
              <Route path="chatbots" element={<Org page={ChatbotsPage} />} />
              <Route path="chatbots/:botId" element={<Org page={ChatbotEditorPage} />} />
              <Route path="sequences" element={<Org page={SequencesPage} />} />
              <Route path="sequences/new" element={<Org page={SequenceEditorPage} />} />
              <Route path="sequences/:sequenceId" element={<Org page={SequenceEditorPage} />} />
              <Route path="routing" element={<Org page={RoutingPage} />} />
              <Route path="analytics" element={<Org page={AnalyticsPage} />} />
              <Route path="billing" element={<Org page={BillingPage} />} />
              <Route path="settings" element={<Org page={SettingsPage} mode="settings" />} />
              <Route path="profile" element={<Org page={SettingsPage} mode="profile" />} />
              <Route path="notifications" element={<Org page={NotificationsPage} />} />
              <Route path="*" element={<NotFound />} />
            </Route>

            <Route path="super" element={<SuperAdminLayout />}>
              <Route index element={<OverviewPage />} />
              <Route path="organizations" element={<OrganizationsPage />} />
              <Route path="support" element={<SupportPage />} />
              <Route path="plans" element={<PlansPage />} />
              <Route path="subscriptions" element={<SubscriptionsPage />} />
              <Route path="usage" element={<UsagePage />} />
              <Route path="health" element={<HealthPage />} />
              <Route path="audit" element={<PlatformAuditPage />} />
              <Route path="settings" element={<PlatformSettingsPage />} />
              <Route path="*" element={<NotFound />} />
            </Route>
          </Routes>
        </BrowserRouter>
      </ToastProvider>
    </SessionProvider>
  );
}

export default App;
