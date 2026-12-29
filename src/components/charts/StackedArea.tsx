import { memo, useId, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { axisScale, stackedAreaPaths, stackedMax } from "../../lib/chart";
import { t } from "../../lib/i18n";
import { AXIS_BOTTOM, AXIS_LEFT, labelIndexes, useHoverKey, useWidth } from "./frame";

export interface Segment {
  key: string;
  label: string;
  color: string;
  value: number;
}

export interface StackedBar {
  key: string;
  /** Fecha u hora del punto, para el eje y el tooltip. */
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

/** Escalas, series y trazados del gráfico: solo dependen de los datos y del tamaño, no del ratón. */
function layout(bars: StackedBar[], lines: OverlayLine[] | undefined, thresholdValue: number, width: number, height: number) {
  const keys = bars[0]?.segments ?? [];
  // Por posición cuando el orden coincide con el del primer punto (lo normal); si no, por clave.
  const series = keys.map((key, k) => bars.map((b) => (b.segments[k]?.key === key.key ? b.segments[k].value : (b.segments.find((s) => s.key === key.key)?.value ?? 0))));
  const { max, ticks } = axisScale(Math.max(stackedMax(series), ...(lines ?? []).flatMap((l) => l.values), thresholdValue));
  const plotW = Math.max(10, width - AXIS_LEFT);
  const plotH = height - AXIS_BOTTOM;
  const n = bars.length;
  const bands = stackedAreaPaths(series, plotW, plotH, max);
  const x = (i: number) => AXIS_LEFT + (n <= 1 ? plotW / 2 : (i / (n - 1)) * plotW);
  const y = (v: number) => plotH - (v / max) * plotH;
  const slot = plotW / Math.max(1, n - 1);
  return { keys, series, ticks, plotH, n, bands, x, y, slot };
}

type Layout = ReturnType<typeof layout>;

/** Guía y puntos del día señalado: lo único del SVG que cambia al mover el ratón. */
function HoverMarks({ l, hover }: { l: Layout; hover: number }) {
  const hx = l.x(hover);
  let top = 0;
  return (
    <g pointerEvents="none">
      <line className="guide" x1={hx} x2={hx} y1={0} y2={l.plotH} />
      {l.keys.map((s, k) => {
        const v = l.series[k][hover];
        top += v;
        return v > 0 ? <circle key={s.key} className="dot" cx={hx} cy={l.y(top)} r={3.5} fill={s.color} stroke="var(--surface-1)" strokeWidth={2} /> : null;
      })}
    </g>
  );
}

/** Tooltip del día señalado con el valor de cada serie, el total y la línea extra. */
function HoverTip({ l, hover, label, width, format, extra }: { l: Layout; hover: number; label: string; width: number; format: (v: number) => string; extra: string | null }) {
  const total = l.series.reduce((a, s) => a + s[hover], 0);
  return (
    <div role="tooltip" className="tooltip" style={{ left: Math.min(l.x(hover) + 8, Math.max(0, width - 200)), top: 8 }}>
      <div className="tip-title">{label}</div>
      {l.keys
        .map((s, k) => (
          <div key={s.key} className="tip-row">
            <span className="tip-swatch" style={{ background: s.color }} />
            <span className="tip-label">{s.label}</span>
            <span className="tip-value">{format(l.series[k][hover])}</span>
          </div>
        ))
        .reverse()}
      <div className="tip-row tip-total">
        <span className="tip-label">{t("Total")}</span>
        <span className="tip-value">{format(total)}</span>
      </div>
      {extra && <div className="tip-extra">{extra}</div>}
    </div>
  );
}

/**
 * Áreas apiladas (una banda translúcida con su línea por serie) con eje Y, guía al pasar el
 * ratón, tooltip con total y líneas opcionales. Escalas, trazados y la capa fija del SVG se
 * calculan por datos y tamaño; al mover el ratón solo se repintan la guía, los puntos y el tooltip.
 */
export const StackedArea = memo(function StackedArea(p: {
  bars: StackedBar[];
  ariaLabel: string;
  height?: number;
  format?: (v: number) => string;
  axisFormat?: (v: number) => string;
  onBarClick?: (index: number) => void;
  lines?: OverlayLine[];
  threshold?: { value: number; label: string };
  /** Línea extra en el tooltip de cada día. */
  tooltipExtra?: (index: number) => string | null;
  /** Día elegido (se anuncia como seleccionado). */
  selected?: number | null;
  /** Cómo se usa con el teclado. */
  keyHint?: string;
}) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useHoverKey(p.bars.map((b) => b.key));
  const [focused, setFocused] = useState(false);
  const hintId = useId();
  const height = p.height ?? 260;
  const format = p.format ?? fmtDefault;
  const axis = p.axisFormat ?? format;
  const thresholdValue = p.threshold?.value ?? 0;
  const l = useMemo(() => layout(p.bars, p.lines, thresholdValue, width, height), [p.bars, p.lines, thresholdValue, width, height]);
  const { n } = l;
  // El clic lee siempre el manejador actual: los llamadores lo crean en cada pintado.
  const click = useRef(p.onBarClick);
  click.current = p.onBarClick;
  const clickable = !!p.onBarClick;
  const thresholdLabel = p.threshold?.label;
  const fixed = useMemo(
    () => (
      <>
        {l.ticks.map((v) => (
          <g key={v} className="grid">
            <line x1={AXIS_LEFT} x2={width} y1={l.y(v)} y2={l.y(v)} />
            <text x={AXIS_LEFT - 8} y={l.y(v)} dy="0.32em" textAnchor="end" className="axis-text">
              {axis(v)}
            </text>
          </g>
        ))}
        <g transform={`translate(${AXIS_LEFT},0)`}>
          {l.bands.map((b, k) => (
            <path key={`a-${l.keys[k].key}`} className="area" d={b.area} fill={l.keys[k].color} fillOpacity={0.2} />
          ))}
          {l.bands.map((b, k) => (
            <path key={`l-${l.keys[k].key}`} className="line" d={b.line} fill="none" stroke={l.keys[k].color} strokeWidth={1.5} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
          ))}
        </g>
        {p.lines?.map((line) => (
          <path key={line.key} data-line={line.key} className="overlay-line" fill="none" d={line.values.map((v, i) => `${i ? "L" : "M"}${l.x(i)},${l.y(v)}`).join("")} />
        ))}
        {thresholdValue > 0 && (
          <g className="threshold">
            <line x1={AXIS_LEFT} x2={width} y1={l.y(thresholdValue)} y2={l.y(thresholdValue)} />
            <text x={width - 4} y={l.y(thresholdValue) - 4} textAnchor="end">
              {thresholdLabel}
            </text>
          </g>
        )}
        {labelIndexes(n).map((i) => (
          <text key={i} x={l.x(i)} y={height - 6} textAnchor={n > 1 && i === n - 1 ? "end" : "middle"} className="axis-text">
            {p.bars[i].label}
          </text>
        ))}
        {p.bars.map((b, i) => (
          <g key={b.key} data-bar={b.key}>
            <rect
              className="hit"
              x={l.x(i) - l.slot / 2}
              y={0}
              width={l.slot}
              height={l.plotH}
              fill="transparent"
              onMouseEnter={() => setHover(i)}
              onClick={clickable ? () => click.current?.(i) : undefined}
              style={clickable ? { cursor: "pointer" } : undefined}
            />
          </g>
        ))}
      </>
    ),
    [l, n, width, height, axis, p.lines, p.bars, thresholdValue, thresholdLabel, clickable, setHover],
  );
  const label = hover === null ? "" : p.bars[hover].label;
  const extra = hover === null ? null : (p.tooltipExtra?.(hover) ?? null);
  const total = hover === null ? 0 : l.series.reduce((a, s) => a + s[hover], 0);
  const announce = focused && hover !== null ? `${label}: ${format(total)}${hover === p.selected ? `, ${t("seleccionado")}` : ""}` : "";
  const onKeyDown = (e: KeyboardEvent) => {
    const at = hover ?? n - 1;
    const moves: Record<string, number> = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: n - 1 };
    if (e.key in moves) {
      e.preventDefault();
      setHover(Math.min(n - 1, Math.max(0, moves[e.key])));
    } else if ((e.key === "Enter" || e.key === " ") && p.onBarClick && hover !== null) {
      e.preventDefault();
      p.onBarClick(hover);
    }
  };
  const keyboard = n
    ? {
        tabIndex: 0,
        role: "group",
        "aria-label": p.ariaLabel,
        "aria-describedby": hintId,
        onKeyDown,
        onFocus: () => {
          setFocused(true);
          setHover(p.selected ?? n - 1);
        },
        onBlur: () => {
          setFocused(false);
          setHover(null);
        },
      }
    : {};

  return (
    <div className="chart" ref={ref} {...keyboard}>
      <svg role="img" aria-label={p.ariaLabel} width="100%" height={height} viewBox={`0 0 ${width} ${height}`} className="chart-svg" onMouseLeave={() => setHover(null)}>
        {fixed}
        {hover !== null && <HoverMarks l={l} hover={hover} />}
      </svg>
      {hover !== null && <HoverTip l={l} hover={hover} label={label} width={width} format={format} extra={extra} />}
      {n > 0 && (
        <>
          <span id={hintId} className="sr-only">
            {p.keyHint ?? t("Usa las flechas para recorrer el gráfico")}
          </span>
          <span aria-live="polite" className="sr-only">
            {announce}
          </span>
        </>
      )}
    </div>
  );
});
