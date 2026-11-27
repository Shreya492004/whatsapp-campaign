import { useId, useState } from "react";

export interface BarDatum {
  label: string;
  /** Short axis label; defaults to label. */
  tick?: string;
  value: number;
}

interface BarChartProps {
  title: string;
  data: BarDatum[];
  formatValue?: (value: number) => string;
  height?: number;
  /** Show every nth tick label to avoid collisions. */
  tickEvery?: number;
}

/**
 * Single-series vertical bar chart: thin rounded bars anchored to the
 * baseline, recessive grid, per-bar hover/focus tooltip and a table fallback.
 * One series needs no legend; the title names it.
 */
export function BarChart({ title, data, formatValue = String, height = 180, tickEvery = 1 }: BarChartProps) {
  const [active, setActive] = useState<number | null>(null);
  const tableId = useId();
  const max = Math.max(1, ...data.map((d) => d.value));
  const niceMax = niceCeil(max);
  const gridlines = [niceMax, niceMax / 2, 0];

  return (
    <figure className="chart">
      <figcaption className="chart-title">{title}</figcaption>
      <div className="chart-body" style={{ height }}>
        <div className="chart-axis" aria-hidden="true">
          {gridlines.map((g) => (
            <span key={g}>{formatValue(Math.round(g))}</span>
          ))}
        </div>
        <div className="chart-plot" role="img" aria-label={`${title}. Data table follows.`} aria-describedby={tableId}>
          {gridlines.map((g) => (
            <span key={g} className="chart-grid" style={{ bottom: `${(g / niceMax) * 100}%` }} />
          ))}
          <div className="chart-bars" onMouseLeave={() => setActive(null)}>
            {data.map((d, i) => (
              <div
                key={d.label}
                className={`chart-col${active === i ? " chart-col-active" : ""}`}
                onMouseEnter={() => setActive(i)}
              >
                <span className="chart-bar" style={{ height: d.value ? `max(2px, ${(d.value / niceMax) * 100}%)` : 0 }} />
                {active === i && (
                  <span className={`chart-tooltip${i > data.length * 0.7 ? " chart-tooltip-left" : ""}`}>
                    <span className="chart-tooltip-label">{d.label}</span>
                    <strong>{formatValue(d.value)}</strong>
                  </span>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>
      <div className="chart-ticks" aria-hidden="true">
        {data.map((d, i) => (
          <span key={d.label}>{i % tickEvery === 0 ? (d.tick ?? d.label) : ""}</span>
        ))}
      </div>
      <table className="visually-hidden" id={tableId}>
        <caption>{title}</caption>
        <tbody>
          {data.map((d) => (
            <tr key={d.label}>
              <th scope="row">{d.label}</th>
              <td>{formatValue(d.value)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}

function niceCeil(value: number): number {
  if (value <= 4) return 4;
  const magnitude = 10 ** Math.floor(Math.log10(value));
  const steps = [1, 2, 2.5, 5, 10];
  const step = steps.find((s) => s * magnitude >= value) ?? 10;
  return step * magnitude;
}
