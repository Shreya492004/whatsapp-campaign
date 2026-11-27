import { useState } from "react";
import { Modal } from "../../../../components/common/Modal";
import type { SignupResult, WhatsAppAccount } from "../../../../types/whatsapp";
import { MetaAuthorizeStep } from "./MetaAuthorizeStep";
import { SignupIntroStep } from "./SignupIntroStep";
import { SignupResultStep } from "./SignupResultStep";

export type ConnectMode = { kind: "new" } | { kind: "reconnect"; account: WhatsAppAccount };

type Step = "intro" | "meta" | "result";

const STEP_LABELS: Record<Step, string> = {
  intro: "Step 1 of 3 · Before you start",
  meta: "Step 2 of 3 · Authorize in Meta",
  result: "Step 3 of 3 · Done",
};

interface ConnectAccountModalProps {
  mode: ConnectMode | null;
  onClose: () => void;
  onConnect: (result: SignupResult) => Promise<WhatsAppAccount>;
  onReconnect: (accountId: string) => Promise<WhatsAppAccount>;
}

/** Three-step Embedded Signup flow, used for new numbers and for reconnecting. */
export function ConnectAccountModal({ mode, onClose, onConnect, onReconnect }: ConnectAccountModalProps) {
  const [step, setStep] = useState<Step>("intro");
  const [connected, setConnected] = useState<WhatsAppAccount | null>(null);
  const reconnectAccount = mode?.kind === "reconnect" ? mode.account : null;

  function close() {
    setStep("intro");
    setConnected(null);
    onClose();
  }

  async function authorize(result: SignupResult) {
    const account = reconnectAccount ? await onReconnect(reconnectAccount.id) : await onConnect(result);
    setConnected(account);
    setStep("result");
  }

  const title =
    step === "result"
      ? reconnectAccount
        ? "Number reconnected"
        : "Number connected"
      : reconnectAccount
        ? `Reconnect ${reconnectAccount.displayName}`
        : "Connect a WhatsApp number";

  return (
    <Modal open={mode !== null} title={title} description={STEP_LABELS[step]} onClose={close}>
      {step === "intro" && (
        <SignupIntroStep reconnectAccount={reconnectAccount} onCancel={close} onContinue={() => setStep("meta")} />
      )}
      {step === "meta" && (
        <MetaAuthorizeStep reconnectAccount={reconnectAccount} onBack={() => setStep("intro")} onAuthorize={authorize} />
      )}
      {step === "result" && connected && <SignupResultStep account={connected} onDone={close} />}
    </Modal>
  );
}
