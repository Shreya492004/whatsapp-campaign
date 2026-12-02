import { useMemo, useState } from "react";
import { Link, useNavigate } from "react-router";
import { Button } from "../../../components/common/Button";
import { Icon } from "../../../components/icons/Icon";
import type { Campaign } from "../../../types/campaigns";
import { formatTime } from "../../../utils/time";
import { CAMPAIGN_STATUS } from "../campaignMeta";

interface PlannerItem {
  id: string;
  name: string;
  status: Campaign["status"];
  at: string;
}

const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const monthFormat = new Intl.DateTimeFormat(undefined, { month: "long", year: "numeric" });
const pad = (n: number) => String(n).padStart(2, "0");
const sameDay = (a: Date, b: Date) => a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();

/** Six Monday-first weeks covering the month. */
function monthGrid(month: Date): Date[] {
  const first = new Date(month.getFullYear(), month.getMonth(), 1);
  const offset = (first.getDay() + 6) % 7;
  return Array.from({ length: 42 }, (_, i) => new Date(month.getFullYear(), month.getMonth(), 1 - offset + i));
}

/** Month calendar of scheduled and sent campaigns. "+" on a future day starts a campaign scheduled for that day. */
export function CampaignPlanner({ items, canSchedule }: { items: PlannerItem[]; canSchedule: boolean }) {
  const navigate = useNavigate();
  const [month, setMonth] = useState(() => new Date(new Date().getFullYear(), new Date().getMonth(), 1));
  const [layout, setLayout] = useState<"calendar" | "list">("calendar");
  const today = new Date();
  const days = useMemo(() => monthGrid(month), [month]);
  const inMonth = items.filter((i) => {
    const d = new Date(i.at);
    return d.getFullYear() === month.getFullYear() && d.getMonth() === month.getMonth();
  });

  function shift(by: number) {
    setMonth(new Date(month.getFullYear(), month.getMonth() + by, 1));
  }

  function planOn(day: Date) {
    navigate(`/app/campaigns/new?at=${day.getFullYear()}-${pad(day.getMonth() + 1)}-${pad(day.getDate())}T10:00`);
  }

  return (
    <section className="panel planner" aria-label="Campaign planner">
      <div className="panel-bar">
        <div className="row">
          <Button size="sm" variant="secondary" aria-label="Previous month" onClick={() => shift(-1)}>
            ‹
          </Button>
          <h2 className="panel-title planner-month">{monthFormat.format(month)}</h2>
          <Button size="sm" variant="secondary" aria-label="Next month" onClick={() => shift(1)}>
            ›
          </Button>
          <Button size="sm" variant="ghost" onClick={() => setMonth(new Date(today.getFullYear(), today.getMonth(), 1))}>
            Today
          </Button>
        </div>
        <div className="row planner-legend">
          {(["scheduled", "processing", "completed", "cancelled"] as const).map((s) => (
            <span key={s} className={`planner-dot status-${s}`}>
              {CAMPAIGN_STATUS[s][1]}
            </span>
          ))}
          <div className="segmented" role="radiogroup" aria-label="Planner layout">
            {(["calendar", "list"] as const).map((l) => (
              <button key={l} type="button" role="radio" aria-checked={layout === l} className={layout === l ? "is-on" : undefined} onClick={() => setLayout(l)}>
                {l === "calendar" ? "Calendar" : "List"}
              </button>
            ))}
          </div>
        </div>
      </div>

      {layout === "list" ? (
        inMonth.length === 0 ? (
          <p className="muted-note planner-empty">No campaigns scheduled or sent this month.</p>
        ) : (
          <ul className="planner-list">
            {inMonth.map((i) => (
              <li key={i.id}>
                <time dateTime={i.at}>{new Date(i.at).toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" })} · {formatTime(i.at)}</time>
                <Link to={`/app/campaigns/${i.id}`} className={`planner-chip status-${i.status}`}>
                  {i.name}
                </Link>
                <span className="muted-note">{CAMPAIGN_STATUS[i.status][1]}</span>
              </li>
            ))}
          </ul>
        )
      ) : (
        <div className="planner-grid" role="grid" aria-label={monthFormat.format(month)}>
          {WEEKDAYS.map((w) => (
            <div key={w} className="planner-weekday" role="columnheader">
              {w}
            </div>
          ))}
          {days.map((day) => {
            const dayItems = items.filter((i) => sameDay(new Date(i.at), day));
            const outside = day.getMonth() !== month.getMonth();
            const isToday = sameDay(day, today);
            const future = day >= new Date(today.getFullYear(), today.getMonth(), today.getDate());
            return (
              <div key={day.toISOString()} role="gridcell" className={`planner-day${outside ? " is-outside" : ""}${isToday ? " is-today" : ""}`}>
                <div className="planner-day-head">
                  <span className="planner-date">{day.getDate()}</span>
                  {canSchedule && future && (
                    <button type="button" className="planner-add" aria-label={`Plan a campaign on ${day.toDateString()}`} title="Plan a campaign on this day" onClick={() => planOn(day)}>
                      <Icon name="plus" className="btn-icon" />
                    </button>
                  )}
                </div>
                {dayItems.slice(0, 3).map((i) => (
                  <Link key={i.id} to={`/app/campaigns/${i.id}`} className={`planner-chip status-${i.status}`} title={`${i.name} · ${CAMPAIGN_STATUS[i.status][1]} · ${formatTime(i.at)}`}>
                    {i.name}
                  </Link>
                ))}
                {dayItems.length > 3 && <span className="muted-note">+{dayItems.length - 3} more</span>}
              </div>
            );
          })}
        </div>
      )}
      {inMonth.length === 0 && layout === "calendar" && <p className="muted-note planner-empty">No campaigns scheduled this month{canSchedule ? ". Use + on a day to plan one." : "."}</p>}
    </section>
  );
}
