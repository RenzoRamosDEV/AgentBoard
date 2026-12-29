import { memo, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type FocusEvent, type KeyboardEvent } from "react";
import type { ContributionDay } from "../../lib/api";
import { dayLabels, monthLabels, yearWeeks } from "../../lib/calendar";
import { contribLevel } from "../../lib/chart";
import { fmt } from "../../lib/format";
import { t, tn, type Lang } from "../../lib/i18n";
import { HeatLegend } from "./HeatLegend";

const MOVES: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, ArrowRight: 7, ArrowLeft: -7 };

const localDate = (iso: string) => new Date(Number(iso.slice(0, 4)), Number(iso.slice(5, 7)) - 1, Number(iso.slice(8, 10))).getTime();

/** Índice de celda (`data-i`) del elemento del evento, o `null` si no es una celda. */
const cellIndex = (target: EventTarget) => {
  const i = (target as HTMLElement).dataset?.i;
  return i === undefined ? null : Number(i);
};

/**
 * Calendario de contribuciones del año de `today` (enero a diciembre): semanas en columnas (lunes
 * arriba), navegable con las flechas. Las etiquetas se calculan una vez por datos e idioma, y el
 * foco y las flechas se atienden con un único manejador en la rejilla (`data-i` de cada celda).
 */
export const ContributionCalendar = memo(function ContributionCalendar(p: { days: ContributionDay[]; today: Date; lang: Lang }) {
  const ws = useMemo(() => yearWeeks(p.days, p.today), [p.days, p.today]);
  const weeks = ws.length;
  const { cells, firstPast, lastPast } = useMemo(() => {
    const cells = ws.flat();
    return {
      cells,
      firstPast: cells.findIndex((c) => c.count !== null),
      lastPast: cells.reduce((a, c, i) => (c.count !== null ? i : a), 0),
    };
  }, [ws]);
  const labels = useMemo(
    () =>
      cells.map((c) =>
        c.count === null ? "" : tn(c.count, "{n} contribución el {fecha}", "{n} contribuciones el {fecha}", { n: fmt.int(c.count), fecha: fmt.date(localDate(c.date)) }),
      ),
    // El idioma cambia los textos aunque los datos sean los mismos.
    [cells, p.lang],
  );
  const [active, setActive] = useState(lastPast);
  const [announce, setAnnounce] = useState("");
  const grid = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = scroller.current!;
    el.scrollLeft = el.scrollWidth;
  }, [weeks]);
  const onFocus = (e: FocusEvent) => {
    const i = cellIndex(e.target);
    if (i === null || cells[i].count === null) return;
    setActive(i);
    setAnnounce(labels[i]);
  };
  const onKey = (e: KeyboardEvent) => {
    const i = cellIndex(e.target);
    const d = MOVES[e.key];
    if (i === null || !d) return;
    e.preventDefault();
    const next = i + d;
    if (next < firstPast || next > lastPast) return;
    setActive(next);
    grid.current?.querySelector<HTMLElement>(`[data-i="${next}"]`)?.focus();
  };
  const months = useMemo(() => monthLabels(ws, p.lang), [ws, p.lang]);
  const days = useMemo(() => dayLabels(p.lang), [p.lang]);
  const columns = useMemo(() => ({ gridTemplateColumns: `repeat(${weeks}, minmax(0, 1fr))` }), [weeks]);
  // Las 7 filas de celdas solo se rehacen al cambiar los datos, las etiquetas o la celda activa.
  const rows = useMemo(
    () =>
      Array.from({ length: 7 }, (_, row) => (
        <div role="row" key={row} className="cal-row" style={columns}>
          {ws.map((_, col) => {
            const i = col * 7 + row;
            const c = cells[i];
            const future = c.count === null;
            const level = future ? undefined : contribLevel(c.count!);
            return (
              <span
                key={c.date}
                data-i={i}
                role="gridcell"
                aria-label={labels[i]}
                tabIndex={future ? undefined : i === active ? 0 : -1}
                data-level={level}
                className={`cal-cell ${future ? "cal-future" : ""}`}
                style={future ? undefined : { background: `var(--heat-${level})` }}
                title={labels[i] || undefined}
              />
            );
          })}
        </div>
      )),
    [ws, cells, labels, active, columns],
  );
  return (
    <div className="calendar" style={{ "--weeks": weeks } as CSSProperties}>
      <div ref={scroller} className="cal-scroll">
        <div className="cal-inner">
          <div className="cal-months" style={columns}>
            {months.map((m) => (
              <span key={m.col} style={{ gridColumn: m.col + 1 }}>
                {m.label}
              </span>
            ))}
          </div>
          <div className="cal-body">
            <div className="cal-days">
              {days.map((d, i) => (
                <span key={i}>{d}</span>
              ))}
            </div>
            <div ref={grid} role="grid" aria-label={t("Contribuciones")} className="cal-grid" onFocus={onFocus} onKeyDown={onKey}>
              {rows}
            </div>
          </div>
        </div>
      </div>
      <div className="cal-foot">
        <span aria-live="polite" className="cal-announce">
          {announce}
        </span>
        <HeatLegend />
      </div>
    </div>
  );
});
