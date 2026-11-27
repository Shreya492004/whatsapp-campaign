import { useState } from "react";
import { ActivityLog } from "../../components/common/ActivityLog";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { Tabs, type TabItem } from "../../components/common/Tabs";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { ROLE_LABELS } from "../../types/roles";
import type { Actor } from "../../types/team";
import type { WhatsAppAccount } from "../../types/whatsapp";
import { AccountCard } from "./components/AccountCard";
import { AccountSummary } from "./components/AccountSummary";
import { ConnectAccountModal, type ConnectMode } from "./components/connect/ConnectAccountModal";
import { SetupGuide } from "./components/SetupGuide";
import { useWhatsAppAccounts } from "./useWhatsAppAccounts";
import "./whatsapp-accounts.css";

type TabId = "accounts" | "activity" | "guide";

interface WhatsAppAccountsPageProps {
  actor: Actor;
}

export function WhatsAppAccountsPage({ actor }: WhatsAppAccountsPageProps) {
  const wa = useWhatsAppAccounts(actor);
  const toast = useToast();
  const [tab, setTab] = useState<TabId>("accounts");
  const [connectMode, setConnectMode] = useState<ConnectMode | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);

  const canConnect = hasPermission(actor.role, "whatsapp:connect");
  const canDisconnect = hasPermission(actor.role, "whatsapp:disconnect");
  const data = wa.data;
  const atLimit = data ? data.accounts.length >= data.accountLimit : false;

  if (!hasPermission(actor.role, "whatsapp:view")) {
    return (
      <EmptyState
        icon="lock"
        title="WhatsApp Accounts is restricted"
        message={`The ${ROLE_LABELS[actor.role]} role can't manage WhatsApp connections. Ask your organization's owner or admin.`}
      />
    );
  }

  async function withToast(action: () => Promise<unknown>, success: string) {
    try {
      await action();
      toast(success);
    } catch (err) {
      toast(err instanceof Error ? err.message : "Something went wrong.", "error");
    }
  }

  function askDisconnect(account: WhatsAppAccount) {
    const others = data?.accounts.filter((a) => a.id !== account.id && a.status === "connected") ?? [];
    const defaultNote = account.isDefault
      ? others.length
        ? ` ${others[0].displayName} becomes the default sending account.`
        : " You'll have no default sending account until you connect another number."
      : "";
    setConfirm({
      title: `Disconnect ${account.displayName}?`,
      message: `Zenvora stops sending and receiving messages on ${account.phoneNumber} and scheduled campaigns using it will fail. The number stays registered with Meta, and your contacts and history are kept.${defaultNote}`,
      confirmLabel: "Disconnect",
      destructive: true,
      onConfirm: () => withToast(() => wa.disconnect(account.id), `${account.displayName} disconnected.`),
    });
  }

  const connectButton = canConnect && (
    <Button
      variant="primary"
      icon="plus"
      onClick={() => setConnectMode({ kind: "new" })}
      disabled={!data || atLimit}
      title={atLimit ? "Account limit reached for your plan" : undefined}
    >
      Connect number
    </Button>
  );

  const attention = data?.accounts.filter((a) => a.status === "error").length ?? 0;
  const tabs: TabItem<TabId>[] = [
    { id: "accounts", label: "Accounts", count: data?.accounts.length },
    { id: "activity", label: "Activity" },
    { id: "guide", label: "Setup guide" },
  ];

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "WhatsApp Accounts"]}
        title="WhatsApp Accounts"
        description="Connect your official WhatsApp Business numbers through Meta. Campaigns and the Team Inbox send from these numbers."
        actions={connectButton}
      />

      {wa.loading && !data && <p className="loading">Loading accounts…</p>}

      {wa.error && (
        <div className="alert alert-danger" role="alert">
          {wa.error}{" "}
          <Button size="sm" variant="ghost" onClick={() => void wa.reload()}>
            Try again
          </Button>
        </div>
      )}

      {data && (
        <>
          <AccountSummary data={data} />

          {attention > 0 && (
            <p className="alert alert-danger">
              {attention === 1
                ? "One number has lost its connection to Meta and can't send messages."
                : `${attention} numbers have lost their connection to Meta and can't send messages.`}{" "}
              {canConnect ? "Reconnect below." : "Ask an admin to reconnect."}
            </p>
          )}

          <Tabs label="WhatsApp account sections" tabs={tabs} active={tab} onChange={setTab} />

          <section className="tab-panel" id={`panel-${tab}`} role="tabpanel" aria-labelledby={`tab-${tab}`}>
            {tab === "accounts" &&
              (data.accounts.length === 0 ? (
                <EmptyState
                  icon="chat"
                  title="No WhatsApp number connected"
                  message="Connect your WhatsApp Business number through Meta to start sending campaigns and replying to customers."
                  action={connectButton}
                />
              ) : (
                <div className="account-grid">
                  {data.accounts.map((account) => (
                    <AccountCard
                      key={account.id}
                      account={account}
                      canConnect={canConnect}
                      canDisconnect={canDisconnect}
                      onReconnect={(a) => setConnectMode({ kind: "reconnect", account: a })}
                      onSetDefault={(a) =>
                        void withToast(() => wa.setDefault(a.id), `${a.displayName} is now the default sender.`)
                      }
                      onDisconnect={askDisconnect}
                    />
                  ))}
                </div>
              ))}
            {tab === "activity" && (
              <ActivityLog entries={data.audit} emptyMessage="Connections and changes to numbers appear here." />
            )}
            {tab === "guide" && <SetupGuide />}
          </section>

          {canConnect && !canDisconnect && (
            <p className="muted-note page-footnote">Only the organization owner can disconnect a number.</p>
          )}
        </>
      )}

      <ConnectAccountModal
        mode={connectMode}
        onClose={() => setConnectMode(null)}
        onConnect={async (result) => {
          const account = await wa.connect(result);
          toast(`${account.displayName} connected.`);
          return account;
        }}
        onReconnect={async (id) => {
          const account = await wa.reconnect(id);
          toast(`${account.displayName} reconnected.`);
          return account;
        }}
      />

      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
