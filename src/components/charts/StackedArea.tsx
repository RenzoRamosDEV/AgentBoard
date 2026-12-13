import { useState } from "react";
import { niceMax, stackedAreaPaths, stackedMax, ticks } from "../../lib/chart";
import { t } from "../../lib/i18n";
import { AXIS_BOTTOM, AXIS_LEFT, labelIndexes, useWidth } from "./frame";
import type { StackedBar } from "./StackedBars";

const fmtDefault = (v: number) => v.toFixed(2);

/** Áreas apiladas (una banda translúcida con su línea por serie) con eje Y, guía al pasar el ratón y tooltip con total. */
export function StackedArea(p: { bars: StackedBar[]; ariaLabel: string; height?: number; format?: (v: number) => string; axisFormat?: (v: number) => string }) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number | null>(null);
  const height = p.height ?? 260;
  const format = p.format ?? fmtDefault;
  const axis = p.axisFormat ?? format;
  const keys = p.bars[0]?.segments ?? [];
  const series = keys.map((key) => p.bars.map((b) => b.segments.find((s) => s.key === key.key)?.value ?? 0));
  const max = niceMax(stackedMax(series));
  const plotW = Math.max(10, width - AXIS_LEFT);
  const plotH = height - AXIS_BOTTOM;
  const n = p.bars.length;
  const bands = stackedAreaPaths(series, plotW, plotH, max);
  const x = (i: number) => AXIS_LEFT + (n <= 1 ? plotW / 2 : (i / (n - 1)) * plotW);
  const y = (v: number) => plotH - (v / max) * plotH;
  const slot = plotW / Math.max(1, n - 1);
  const hovered = hover === null ? null : { label: p.bars[hover].label, x: x(hover), values: series.map((s) => s[hover]) };
  const tops = hovered?.values.map((_, k, all) => all.slice(0, k + 1).reduce((a, v) => a + v, 0)) ?? [];

  return (
    <div className="chart" ref={ref}>
      <svg role="img" aria-label={p.ariaLabel} width="100%" height={height} viewBox={`0 0 ${width} ${height}`} className="chart-svg" onMouseLeave={() => setHover(null)}>
        {ticks(max).map((v) => (
          <g key={v} className="grid">
            <line x1={AXIS_LEFT} x2={width} y1={y(v)} y2={y(v)} />
            <text x={AXIS_LEFT - 8} y={y(v)} dy="0.32em" textAnchor="end" className="axis-text">
              {axis(v)}
            </text>
          </g>
        ))}
        <g transform={`translate(${AXIS_LEFT},0)`}>
          {bands.map((b, k) => (
            <path key={`a-${keys[k].key}`} className="area" d={b.area} fill={keys[k].color} fillOpacity={0.2} />
          ))}
          {bands.map((b, k) => (
            <path key={`l-${keys[k].key}`} className="line" d={b.line} fill="none" stroke={keys[k].color} strokeWidth={1.5} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
          ))}
        </g>
        {labelIndexes(n).map((i) => (
          <text key={i} x={x(i)} y={height - 6} textAnchor={n > 1 && i === n - 1 ? "end" : "middle"} className="axis-text">
            {p.bars[i].label}
          </text>
        ))}
        {p.bars.map((b, i) => (
          <rect key={b.key} className="hit" x={x(i) - slot / 2} y={0} width={slot} height={plotH} fill="transparent" onMouseEnter={() => setHover(i)} />
        ))}
        {hovered && (
          <g pointerEvents="none">
            <line className="guide" x1={hovered.x} x2={hovered.x} y1={0} y2={plotH} />
            {keys.map((s, k) =>
              hovered.values[k] > 0 ? <circle key={s.key} className="dot" cx={hovered.x} cy={y(tops[k])} r={3.5} fill={s.color} stroke="var(--surface-1)" strokeWidth={2} /> : null,
            )}
          </g>
        )}
      </svg>
      {hovered && (
        <div role="tooltip" className="tooltip" style={{ left: Math.min(hovered.x + 8, Math.max(0, width - 200)), top: 8 }}>
          <div className="tip-title">{hovered.label}</div>
          {keys
            .map((s, k) => (
              <div key={s.key} className="tip-row">
                <span className="tip-swatch" style={{ background: s.color }} />
                <span className="tip-label">{s.label}</span>
                <span className="tip-value">{format(hovered.values[k])}</span>
              </div>
            ))
            .reverse()}
          <div className="tip-row tip-total">
            <span className="tip-label">{t("Total")}</span>
            <span className="tip-value">{format(tops[tops.length - 1] ?? 0)}</span>
          </div>
        </div>
      )}
    </div>
  );
}
