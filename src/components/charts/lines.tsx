import { axisScale, barGap, slotBar, sparkPaths } from "../../lib/chart";
import { AXIS_BOTTOM, AXIS_LEFT, labelIndexes, topRoundedPath, useHoverKey, useWidth } from "./frame";

const fmtDefault = (v: number) => v.toFixed(2);

/** Área con línea del acento (una sola serie) y marcas opcionales en algunos puntos. */
export function AreaLine(p: { values: number[]; labels: string[]; ariaLabel: string; height?: number; markers?: number[]; format?: (v: number) => string; markerLabel?: string }) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useHoverKey(p.labels);
  const height = p.height ?? 220;
  const format = p.format ?? fmtDefault;
  const { max, ticks } = axisScale(Math.max(0, ...p.values));
  const plotW = Math.max(10, width - AXIS_LEFT);
  const plotH = height - AXIS_BOTTOM;
  const n = p.values.length;
  const x = (i: number) => AXIS_LEFT + (n <= 1 ? plotW / 2 : (i / (n - 1)) * plotW);
  const y = (v: number) => plotH - (v / max) * plotH;
  const line = p.values.map((v, i) => `${i ? "L" : "M"}${x(i)},${y(v)}`).join("");
  const area = n ? `${line}L${x(n - 1)},${plotH}L${x(0)},${plotH}Z` : "";
  return (
    <div className="chart" ref={ref}>
      <svg role="img" aria-label={p.ariaLabel} width="100%" height={height} viewBox={`0 0 ${width} ${height}`} className="chart-svg" onMouseLeave={() => setHover(null)}>
        {ticks.map((v) => (
          <g key={v} className="grid">
            <line x1={AXIS_LEFT} x2={width} y1={y(v)} y2={y(v)} />
            <text x={AXIS_LEFT - 8} y={y(v)} dy="0.32em" textAnchor="end" className="axis-text">
              {format(v)}
            </text>
          </g>
        ))}
        <path d={area} fill="var(--accent-area)" />
        <path d={line} fill="none" stroke="var(--accent)" strokeWidth={2} className="line" />
        {p.markers?.map((i) => (
          <line key={i} className="marker" x1={x(i)} x2={x(i)} y1={0} y2={plotH}>
            {p.markerLabel && <title>{p.markerLabel}</title>}
          </line>
        ))}
        {labelIndexes(n).map((i) => (
          <text key={i} x={x(i)} y={height - 6} textAnchor="middle" className="axis-text">
            {p.labels[i]}
          </text>
        ))}
        {p.values.map((_, i) => (
          <rect key={i} x={x(i) - plotW / Math.max(1, n) / 2} y={0} width={plotW / Math.max(1, n)} height={plotH} fill="transparent" onMouseEnter={() => setHover(i)} />
        ))}
        {hover !== null && <circle cx={x(hover)} cy={y(p.values[hover])} r={4} fill="var(--accent)" stroke="var(--surface-1)" strokeWidth={2} />}
      </svg>
      {hover !== null && (
        <div role="tooltip" className="tooltip" style={{ left: Math.min(x(hover) + 8, Math.max(0, width - 200)), top: 8 }}>
          <div className="tip-title">{p.labels[hover]}</div>
          <div className="tip-row tip-total">
            <span className="tip-value">{format(p.values[hover])}</span>
          </div>
        </div>
      )}
    </div>
  );
}

/**
 * Commits en barras neutras (eje izquierdo) y gasto en línea del acento (eje derecho). El diseño
 * lo exige; cada eje lleva su unidad en el color de su serie y el tooltip ambos valores.
 */
export function DualAxis(p: { labels: string[]; bars: number[]; line: number[]; ariaLabel: string; barLabel: string; lineLabel: string; height?: number; lineFormat?: (v: number) => string }) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useHoverKey(p.labels);
  const height = p.height ?? 240;
  const lineFormat = p.lineFormat ?? fmtDefault;
  const right = AXIS_LEFT;
  const plotW = Math.max(10, width - AXIS_LEFT - right);
  // Hueco arriba para los títulos de eje («Commits», «Gasto en IA»): no pisan la marca superior.
  const top = 28;
  const plotH = height - AXIS_BOTTOM - top;
  const n = Math.max(1, p.labels.length);
  const slot = plotW / n;
  const bar = slotBar(slot, Math.min(barGap(n), slot / 3));
  // Las barras son conteos (commits): marcas enteras.
  const { max: maxBar, ticks: barTicks } = axisScale(Math.max(0, ...p.bars), { integer: true });
  // Mismos tramos que las barras: las etiquetas de la derecha caen sobre la cuadrícula.
  const { max: maxLine, ticks: lineTicks } = axisScale(Math.max(0, ...p.line), { intervals: barTicks.length - 1 });
  const yb = (v: number) => top + plotH - (v / maxBar) * plotH;
  const yl = (v: number) => top + plotH - (v / maxLine) * plotH;
  const cx = (i: number) => AXIS_LEFT + i * slot + slot / 2;
  return (
    <div className="chart" ref={ref}>
      <svg role="img" aria-label={p.ariaLabel} width="100%" height={height} viewBox={`0 0 ${width} ${height}`} className="chart-svg">
        <g className="axis-left">
          <text x={0} y={10} className="axis-text axis-unit">
            {p.barLabel}
          </text>
          {barTicks.map((v) => (
            <g key={v} className="grid">
              <line x1={AXIS_LEFT} x2={width - right} y1={yb(v)} y2={yb(v)} />
              <text x={AXIS_LEFT - 8} y={yb(v)} dy="0.32em" textAnchor="end" className="axis-text">
                {Math.round(v)}
              </text>
            </g>
          ))}
        </g>
        <g className="axis-right">
          <text x={width} y={10} textAnchor="end" className="axis-text axis-unit axis-accent">
            {p.lineLabel}
          </text>
          {lineTicks.map((v) => (
            <text key={v} x={width - right + 8} y={yl(v)} dy="0.32em" className="axis-text axis-accent">
              {lineFormat(v)}
            </text>
          ))}
        </g>
        {p.bars.map((v, i) => (
          <path key={i} className="bar" d={topRoundedPath(AXIS_LEFT + i * slot + bar.offset, yb(v), bar.width, top + plotH - yb(v), 3)} fill="var(--chart-neutral)" opacity={hover === null || hover === i ? 1 : 0.55} />
        ))}
        <path className="line" fill="none" stroke="var(--accent)" strokeWidth={2} d={p.line.map((v, i) => `${i ? "L" : "M"}${cx(i)},${yl(v)}`).join("")} />
        {p.line.length === 1 && <circle className="line-point" cx={cx(0)} cy={yl(p.line[0])} r={3.5} fill="var(--accent)" />}
        {labelIndexes(p.labels.length).map((i) => (
          <text key={i} x={cx(i)} y={height - 6} textAnchor="middle" className="axis-text">
            {p.labels[i]}
          </text>
        ))}
        {p.labels.map((_, i) => (
          <rect key={i} x={AXIS_LEFT + i * slot} y={top} width={slot} height={plotH} fill="transparent" onMouseEnter={() => setHover(i)} onMouseLeave={() => setHover(null)} />
        ))}
      </svg>
      {hover !== null && (
        <div role="tooltip" className="tooltip" style={{ left: Math.min(cx(hover) + 8, Math.max(0, width - 200)), top: 8 }}>
          <div className="tip-title">{p.labels[hover]}</div>
          <div className="tip-row">
            <span className="tip-swatch" style={{ background: "var(--chart-neutral)" }} />
            <span className="tip-label">{p.barLabel}</span>
            <span className="tip-value">{p.bars[hover]}</span>
          </div>
          <div className="tip-row">
            <span className="tip-swatch" style={{ background: "var(--accent)" }} />
            <span className="tip-label">{p.lineLabel}</span>
            <span className="tip-value">{lineFormat(p.line[hover])}</span>
          </div>
        </div>
      )}
    </div>
  );
}

/** Minigráfico sin ejes: área y línea de `color`; con `label` es una imagen accesible y si no, decorativo. */
export function Sparkline(p: { values: number[]; color: string; width: number; height: number; className: string; areaFill?: string; label?: string }) {
  const { line, area } = sparkPaths(p.values, p.width, p.height);
  const a11y = p.label ? { role: "img", "aria-label": p.label } : { "aria-hidden": true };
  return (
    <svg className={p.className} viewBox={`0 0 ${p.width} ${p.height}`} preserveAspectRatio="none" {...a11y}>
      <path d={area} fill={p.areaFill ?? p.color} fillOpacity={p.areaFill ? undefined : 0.15} />
      <path d={line} fill="none" stroke={p.color} strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
    </svg>
  );
}
