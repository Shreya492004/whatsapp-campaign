import { Button } from "../../../components/common/Button";
import type { Rating, RatingScore } from "../../../types/inbox";
import { formatDateTime } from "../../../utils/time";

interface RatingPanelProps {
  ratings: Rating[];
  actorId: string;
  canRecord: boolean;
  memberName: (id: string) => string;
  onRecord: (score: RatingScore) => void;
}

const SCORES: RatingScore[] = [1, 2, 3, 4, 5];

/** A conversation's satisfaction ratings, newest first. */
export function RatingPanel({ ratings, actorId, canRecord, memberName, onRecord }: RatingPanelProps) {
  if (ratings.length === 0) return null;
  const pending = ratings.filter((r) => r.score === null).at(-1);

  return (
    <>
      <h3 className="section-heading">Satisfaction rating</h3>
      <ul className="history-list">
        {[...ratings].reverse().map((r) => (
          <li key={r.id}>
            <span>
              {r.score === null ? "Waiting for the customer" : `${r.score} / 5`} · {memberName(r.agentId)}
            </span>
            <span className="muted-note">{formatDateTime(r.ratedAt ?? r.askedAt)}</span>
          </li>
        ))}
      </ul>
      {/* No real replies arrive in the demo. Nobody may score their own chat. */}
      {pending && canRecord && pending.agentId !== actorId && (
        <div className="rating-demo" role="group" aria-label="Demo: customer's rating">
          <span className="muted-note">Demo: customer's rating</span>
          <div className="row">
            {SCORES.map((score) => (
              <Button key={score} size="sm" variant="secondary" aria-label={`Record rating ${score}`} onClick={() => onRecord(score)}>
                {score}
              </Button>
            ))}
          </div>
        </div>
      )}
    </>
  );
}
