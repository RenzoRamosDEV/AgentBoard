import { useLayoutEffect, useRef, type ReactNode } from "react";
import { barWidth, heatLevel } from "../../lib/chart";
import { HeatLegend } from "./HeatLegend";

export interface DonutItem {
  key: string;
  label: string;
  value: number;
  color: string;
}

const arc = (cx: number, cy: number, r: number, a0: number, a1: number) => {
  const p = (a: number) => [cx + r * Math.sin(a), cy - r * Math.cos(a)];
  const [x0, y0] = p(a0);
  const [x1, y1] = p(a1);
  return `M${x0},${y0}A${r},${r} 0 ${a1 - a0 > Math.PI ? 1 : 0} 1 ${x1},${y1}`;
};

/** Anillo con un arco por elemento (separados 1 px de superficie) y el total en el centro. */
export function Donut(p: { items: DonutItem[]; ariaLabel: string; center: ReactNode; centerSub?: ReactNode; size?: number }) {
  const size = p.size ?? 168;
  const stroke = 18;
  const r = (size - stroke) / 2;
  const total = p.items.reduce((a, x) => a + Math.max(0, x.value), 0);
  let a = 0;
  const gap = p.items.length > 1 ? 0.02 : 0;
  return (
    <div className="donut" style={{ width: size, height: size }}>
      <svg role="img" aria-label={p.ariaLabel} width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="var(--surface-2)" strokeWidth={stroke} />
        {total > 0 &&
          p.items.map((x) => {
            const span = (Math.max(0, x.value) / total) * Math.PI * 2;
            const a0 = a;
            a += span;
            const end = span >= Math.PI * 2 - 1e-6 ? a0 + Math.PI * 2 - 1e-4 : a - gap;
            return (
              <path key={x.key} className="arc" d={arc(size / 2, size / 2, r, a0, Math.max(a0, end))} fill="none" stroke={x.color} strokeWidth={stroke}>
                <title>{x.label}</title>
              </path>
            );
          })}
      </svg>
      <div className="donut-center">
        <span className="donut-value">{p.center}</span>
        {p.centerSub && <span className="donut-sub">{p.centerSub}</span>}
      </div>
    </div>
  );
}

/** Barras horizontales proporcionales al mayor valor, con etiqueta y cifra. */
export function HBars(p: { items: { key: string; label: ReactNode; value: number; text: ReactNode; color?: string; lead?: ReactNode }[]; ariaLabel: string }) {
  const max = Math.max(0, ...p.items.map((x) => x.value));
  return (
    <div role="img" aria-label={p.ariaLabel} className="hbars">
      {p.items.map((x) => (
        <div key={x.key} className="hbar">
          <span className="hbar-label">
            {x.lead}
            {x.label}
          </span>
          <span className="hbar-track">
            <span className="hbar-fill" style={{ width: barWidth(x.value, max), background: x.color ?? "var(--accent)" }} />
          </span>
          <span className="hbar-text">{x.text}</span>
        </div>
      ))}
    </div>
  );
}

/** Barra de progreso acotada a 0–100 %. */
export function ProgressBar({ value, max, label, tone = "accent" }: { value: number; max: number; label: string; tone?: "accent" | "error" | "warning" | "line" }) {
  const pct = max > 0 ? Math.max(0, Math.min(100, Math.round((value / max) * 100))) : 0;
  return (
    <div role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct} className={`progress progress-${tone}`}>
      <span className="progress-fill" style={{ width: `${pct}%` }} />
    </div>
  );
}

/** Barra decorativa de `value` sobre `max` junto a una cifra que ya la explica. */
export function Meter({ value, max, tone = "accent", height }: { value: number; max: number; tone?: "accent" | "neutral"; height?: number }) {
  return (
    <span className={`meter meter-${tone}`} aria-hidden="true" style={height ? { height } : undefined}>
      <span style={{ width: barWidth(value, max) }} />
    </span>
  );
}

/** Mapa de calor en 5 niveles del acento según la fracción del máximo, con celdas cuadradas y cabecera de fechas. */
export function Heatmap(p: {
  rows: { key: string; label: string }[];
  cols: { key: string; label: string; tick?: string }[];
  value: (row: string, col: string) => number;
  format: (v: number) => string;
  ariaLabel: string;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = scroller.current!;
    el.scrollLeft = el.scrollWidth;
  }, [p.cols.length]);
  const max = Math.max(0, ...p.rows.flatMap((r) => p.cols.map((c) => p.value(r.key, c.key))));
  const template = { gridTemplateColumns: `140px repeat(${p.cols.length}, 12px)` };
  return (
    <div className="heatmap-wrap">
      <div ref={scroller} className="heatmap-scroll">
        <div role="img" aria-label={p.ariaLabel} className="heatmap">
          <div className="heat-ticks" style={template}>
            {p.cols.map((c, i) =>
              c.tick ? (
                <span key={c.key} style={{ gridColumn: i + 2 }}>
                  {c.tick}
                </span>
              ) : null,
            )}
          </div>
          {p.rows.map((r) => (
            <div key={r.key} className="heat-row" style={template}>
              <span className="heat-label">{r.label}</span>
              {p.cols.map((c) => {
                const v = p.value(r.key, c.key);
                const level = heatLevel(v, max);
                return <span key={c.key} className="heat-cell" data-level={level} style={{ background: `var(--heat-${level})` }} title={`${r.label} · ${c.label}: ${p.format(v)}`} />;
              })}
            </div>
          ))}
        </div>
      </div>
      <div className="heat-foot">
        <HeatLegend />
      </div>
    </div>
  );
}
