import { Badge, type BadgeTone } from "../../../components/common/Badge";
import type { ConnectionStatus, QualityRating, VerificationStatus } from "../../../types/whatsapp";

const connection: Record<ConnectionStatus, [BadgeTone, string]> = {
  connected: ["success", "Connected"],
  pending: ["warning", "Setting up"],
  error: ["danger", "Action needed"],
};

export function ConnectionBadge({ status }: { status: ConnectionStatus }) {
  const [tone, label] = connection[status];
  return <Badge tone={tone}>{label}</Badge>;
}

const verification: Record<VerificationStatus, [BadgeTone, string]> = {
  verified: ["success", "Business verified"],
  pending: ["warning", "Verification in review"],
  unverified: ["neutral", "Business not verified"],
};

export function VerificationBadge({ status }: { status: VerificationStatus }) {
  const [tone, label] = verification[status];
  return <Badge tone={tone}>{label}</Badge>;
}

const quality: Record<QualityRating, [BadgeTone, string]> = {
  high: ["success", "High"],
  medium: ["warning", "Medium"],
  low: ["danger", "Low"],
  unknown: ["neutral", "Not rated yet"],
};

export function QualityBadge({ rating }: { rating: QualityRating }) {
  const [tone, label] = quality[rating];
  return <Badge tone={tone}>{label}</Badge>;
}
