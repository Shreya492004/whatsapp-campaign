import { Badge } from "../../../components/common/Badge";
import { formatDuration } from "../../../utils/time";

/** How long a customer has been waiting for a reply; red once past the target. */
export function WaitingBadge({ since, overdue }: { since: string; overdue: boolean }) {
  const waited = formatDuration(Math.max(0, Date.now() - new Date(since).getTime()));
  return <Badge tone={overdue ? "danger" : "brand"}>{overdue ? `Overdue ${waited}` : `Waiting ${waited}`}</Badge>;
}
