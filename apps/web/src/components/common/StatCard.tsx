import type { ReactNode } from "react";

interface StatCardProps {
  label: ReactNode;
  value: ReactNode;
  note?: ReactNode;
  tone?: "default" | "danger" | "success";
}

export function StatCard({ label, value, note, tone = "default" }: StatCardProps) {
  return (
    <div className="summary-card">
      <div className="summary-label">{label}</div>
      <div className={`summary-value${tone !== "default" ? ` summary-value-${tone}` : ""}`}>{value}</div>
      {note && <p className="summary-note">{note}</p>}
    </div>
  );
}

interface MeterProps {
  label: string;
  used: number;
  limit: number | null;
  format?: (value: number) => string;
}

/** Usage bar. A null limit means unlimited/custom. */
export function Meter({ label, used, limit, format = String }: MeterProps) {
  const percent = limit ? Math.min(100, Math.round((used / limit) * 100)) : 0;
  const full = limit !== null && used >= limit;
  return (
    <div className="usage-row">
      <div className="usage-head">
        <span>{label}</span>
        <span className={full ? "usage-full" : undefined}>
          {format(used)} {limit === null ? "· Custom" : `of ${format(limit)}`}
        </span>
      </div>
      <div
        className={`meter${full ? " meter-full" : ""}`}
        role="meter"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={limit ?? used}
        aria-valuenow={used}
      >
        <span style={{ width: `${limit === null ? 4 : percent}%` }} />
      </div>
    </div>
  );
}
