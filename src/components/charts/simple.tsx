import { useLayoutEffect, useRef, type ReactNode } from "react";
import { barWidth, heatLevel } from "../../lib/chart";
import { fmt } from "../../lib/format";
import { HeatLegend } from "./HeatLegend";

export interface ShareItem {
  key: string;
  label: string;
  value: number;
  color: string;
}

/** Barra única apilada al 100 % con un segmento por elemento y, debajo, la lista con importe y porcentaje. */
export function ShareBar(p: { items: ShareItem[]; ariaLabel: string; format: (v: number) => string; footer?: ReactNode }) {
  const total = p.items.reduce((a, x) => a + x.value, 0);
  const rows = p.items.map((x) => ({ ...x, share: total > 0 ? x.value / total : 0 }));
  return (
    <div className="share">
      <div role="img" aria-label={p.ariaLabel} className="share-bar">
        {total > 0 &&
          rows.map((x) => (
            <span key={x.key} className="share-seg" style={{ width: `${x.share * 100}%`, background: x.color }} title={`${x.label} · ${p.format(x.value)} · ${fmt.pct(x.share)}`} />
          ))}
      </div>
      <div className="share-list">
        {rows.map((x) => (
          <div key={x.key} className="share-row">
            <span className="legend-swatch" style={{ background: x.color }} />
            <span className="ellipsis">{x.label}</span>
            <span className="num">{p.format(x.value)}</span>
            <span className="num">{fmt.pct(x.share)}</span>
          </div>
        ))}
      </div>
      {p.footer && <div className="share-foot">{p.footer}</div>}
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
