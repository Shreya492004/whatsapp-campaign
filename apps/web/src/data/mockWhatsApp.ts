import type { WhatsAppAccount } from "../types/whatsapp";

const MINUTE = 60_000;
const DAY = 86_400_000;
const ago = (ms: number) => new Date(Date.now() - ms).toISOString();

export const seedAccounts: WhatsAppAccount[] = [
  {
    id: "00000000-0000-4000-8000-000000050001",
    businessName: "Demo Company Pvt Ltd",
    displayName: "Demo Company",
    phoneNumber: "+91 98765 43210",
    wabaId: "104857300112233",
    phoneNumberId: "109283746501234",
    status: "connected",
    verification: "verified",
    quality: "high",
    messagingLimit: "1K business-initiated / 24h",
    isDefault: true,
    connectedAt: ago(200 * DAY),
    connectedBy: "Taylor Morgan",
    lastWebhookAt: ago(4 * MINUTE),
    error: null,
  },
  {
    id: "00000000-0000-4000-8000-000000050002",
    businessName: "Demo Company Pvt Ltd",
    displayName: "Demo Support",
    phoneNumber: "+91 91234 56780",
    wabaId: "104857300112233",
    phoneNumberId: "109283746509876",
    status: "error",
    verification: "verified",
    quality: "medium",
    messagingLimit: "1K business-initiated / 24h",
    isDefault: false,
    connectedAt: ago(90 * DAY),
    connectedBy: "Priya Shah",
    lastWebhookAt: ago(3 * DAY),
    error: {
      code: "190",
      message: "Meta access was revoked or has expired.",
      hint: "Someone may have removed Zenvora's access in Meta Business Settings. Reconnect to authorize again; no messages can be sent from this number until then.",
    },
  },
];

