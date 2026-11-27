import { Badge } from "../../../components/common/Badge";
import type { ConsentStatus } from "../../../types/contacts";

const MAP: Record<ConsentStatus, [tone: "success" | "danger" | "neutral", label: string]> = {
  opted_in: ["success", "Opted in"],
  opted_out: ["danger", "Opted out"],
  unknown: ["neutral", "No consent"],
};

export const CONSENT_LABELS: Record<ConsentStatus, string> = {
  opted_in: "Opted in",
  opted_out: "Opted out",
  unknown: "No consent recorded",
};

export function ConsentBadge({ consent }: { consent: ConsentStatus }) {
  const [tone, label] = MAP[consent];
  return <Badge tone={tone}>{label}</Badge>;
}
