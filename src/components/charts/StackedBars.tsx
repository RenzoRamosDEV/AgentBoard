import { useState } from "react";
import { barGap, niceMax, ticks } from "../../lib/chart";
import { t } from "../../lib/i18n";
import { AXIS_BOTTOM, AXIS_LEFT, labelIndexes, topRoundedPath, useWidth } from "./frame";

export interface Segment {
  key: string;
  label: string;
  color: string;
  value: number;
}

export interface StackedBar {
  key: string;
  /** Fecha u hora de la barra, para el eje y el tooltip. */
  label: string;
  /** De abajo arriba. */
  segments: Segment[];
}

export interface OverlayLine {
  key: string;
  label: string;
  values: number[];
}

const fmtDefault = (v: number) => v.toFixed(2);

/** Barras apiladas con eje Y, hover que atenúa las demás, tooltip con total y líneas opcionales. */
export function StackedBars(p: {
  bars: StackedBar[];
  ariaLabel: string;
  height?: number;
  format?: (v: number) => string;
  axisFormat?: (v: number) => string;
  onBarClick?: (index: number) => void;
  lines?: OverlayLine[];
  threshold?: { value: number; label: string };
  /** Línea extra en el tooltip de cada barra. */
  tooltipExtra?: (index: number) => string | null;
}) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number | null>(null);
  const height = p.height ?? 260;
  const format = p.format ?? fmtDefault;
  const axis = p.axisFormat ?? format;
  const totals = p.bars.map((b) => b.segments.reduce((a, s) => a + s.value, 0));
  const max = niceMax(Math.max(0, ...totals, ...(p.lines ?? []).flatMap((l) => l.values), p.threshold?.value ?? 0));
  const plotW = Math.max(10, width - AXIS_LEFT);
  const plotH = height - AXIS_BOTTOM;
  const n = Math.max(1, p.bars.length);
  const slot = plotW / n;
  const gap = Math.min(barGap(n), slot / 3);
  const barW = Math.max(1, slot - gap);
  const y = (v: number) => plotH - (v / max) * plotH;
  const xOf = (i: number) => AXIS_LEFT + i * slot + gap / 2;

  return (
    <div className="chart" ref={ref}>
      <svg role="img" aria-label={p.ariaLabel} width="100%" height={height} viewBox={`0 0 ${width} ${height}`} className="chart-svg">
        {ticks(max).map((v) => (
          <g key={v} className="grid">
            <line x1={AXIS_LEFT} x2={width} y1={y(v)} y2={y(v)} />
            <text x={AXIS_LEFT - 8} y={y(v)} dy="0.32em" textAnchor="end" className="axis-text">
              {axis(v)}
            </text>
          </g>
        ))}
        {p.bars.map((b, i) => {
          let base = 0;
          const visible = b.segments.filter((s) => s.value > 0);
          return (
            <g key={b.key} data-bar={b.key} opacity={hover === null || hover === i ? 1 : 0.55}>
              {visible.map((s, j) => {
                const y0 = y(base);
                base += s.value;
                const y1 = y(base);
                const h = Math.max(0, y0 - y1 - (j < visible.length - 1 ? 1 : 0));
                const top = j === visible.length - 1;
                return (
                  <g key={s.key}>
                    <rect className="seg" x={xOf(i)} y={y1} width={barW} height={top ? 0 : h} fill={s.color} />
                    {top && <path className="seg-top" d={topRoundedPath(xOf(i), y1, barW, h, 3)} fill={s.color} />}
                  </g>
                );
              })}
              <rect
                className="hit"
                x={AXIS_LEFT + i * slot}
                y={0}
                width={slot}
                height={plotH}
                fill="transparent"
                onMouseEnter={() => setHover(i)}
                onMouseLeave={() => setHover(null)}
                onClick={p.onBarClick ? () => p.onBarClick!(i) : undefined}
                style={p.onBarClick ? { cursor: "pointer" } : undefined}
              />
            </g>
          );
        })}
        {p.lines?.map((l) => (
          <path
            key={l.key}
            data-line={l.key}
            className="overlay-line"
            fill="none"
            d={l.values.map((v, i) => `${i ? "L" : "M"}${xOf(i) + barW / 2},${y(v)}`).join("")}
          />
        ))}
        {p.threshold && p.threshold.value > 0 && (
          <g className="threshold">
            <line x1={AXIS_LEFT} x2={width} y1={y(p.threshold.value)} y2={y(p.threshold.value)} />
          </g>
        )}
        {labelIndexes(p.bars.length).map((i) => (
          <text key={i} x={xOf(i) + barW / 2} y={height - 6} textAnchor="middle" className="axis-text">
            {p.bars[i].label}
          </text>
        ))}
      </svg>
      {hover !== null && p.bars[hover] && (
        <div role="tooltip" className="tooltip" style={{ left: Math.min(Math.max(0, xOf(hover) + barW + 8), Math.max(0, width - 200)), top: 8 }}>
          <div className="tip-title">{p.bars[hover].label}</div>
          {p.bars[hover].segments
            .filter((s) => s.value > 0)
            .slice()
            .reverse()
            .map((s) => (
              <div key={s.key} className="tip-row">
                <span className="tip-swatch" style={{ background: s.color }} />
                <span className="tip-label">{s.label}</span>
                <span className="tip-value">{format(s.value)}</span>
              </div>
            ))}
          <div className="tip-row tip-total">
            <span className="tip-label">{t("Total")}</span>
            <span className="tip-value">{format(totals[hover])}</span>
          </div>
          {p.tooltipExtra?.(hover) && <div className="tip-extra">{p.tooltipExtra(hover)}</div>}
        </div>
      )}
    </div>
  );
}
