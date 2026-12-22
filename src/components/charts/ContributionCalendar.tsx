import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import type { ContributionDay } from "../../lib/api";
import { dayLabels, monthLabels, yearWeeks } from "../../lib/calendar";
import { contribLevel } from "../../lib/chart";
import { fmt } from "../../lib/format";
import { t, tn, type Lang } from "../../lib/i18n";
import { HeatLegend } from "./HeatLegend";

const MOVES: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, ArrowRight: 7, ArrowLeft: -7 };

const localDate = (iso: string) => new Date(Number(iso.slice(0, 4)), Number(iso.slice(5, 7)) - 1, Number(iso.slice(8, 10))).getTime();

/** Calendario de contribuciones del año de `today` (enero a diciembre): semanas en columnas (lunes arriba), navegable con las flechas. */
export function ContributionCalendar(p: { days: ContributionDay[]; today: Date; lang: Lang }) {
  const ws = useMemo(() => yearWeeks(p.days, p.today), [p.days, p.today]);
  const weeks = ws.length;
  const cells = ws.flat();
  const firstPast = cells.findIndex((c) => c.count !== null);
  const lastPast = cells.reduce((a, c, i) => (c.count !== null ? i : a), 0);
  const [active, setActive] = useState(lastPast);
  const [announce, setAnnounce] = useState("");
  const refs = useRef<(HTMLSpanElement | null)[]>([]);
  const scroller = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = scroller.current!;
    el.scrollLeft = el.scrollWidth;
  }, [weeks]);
  const label = (i: number) => {
    const c = cells[i];
    return c.count === null ? "" : tn(c.count, "{n} contribución el {fecha}", "{n} contribuciones el {fecha}", { n: fmt.int(c.count), fecha: fmt.date(localDate(c.date)) });
  };
  const onKey = (e: KeyboardEvent, i: number) => {
    const d = MOVES[e.key];
    if (!d) return;
    e.preventDefault();
    const next = i + d;
    if (next < firstPast || next > lastPast) return;
    setActive(next);
    refs.current[next]?.focus();
  };
  const months = monthLabels(ws, p.lang);
  const days = dayLabels(p.lang);
  const columns = { gridTemplateColumns: `repeat(${weeks}, minmax(0, 1fr))` };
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
            <div role="grid" aria-label={t("Contribuciones")} className="cal-grid">
              {Array.from({ length: 7 }, (_, row) => (
                <div role="row" key={row} className="cal-row" style={columns}>
                  {ws.map((_, col) => {
                    const i = col * 7 + row;
                    const c = cells[i];
                    const future = c.count === null;
                    return (
                      <span
                        key={c.date}
                        ref={(el) => {
                          refs.current[i] = el;
                        }}
                        role="gridcell"
                        aria-label={label(i)}
                        tabIndex={future ? undefined : i === active ? 0 : -1}
                        data-level={future ? undefined : contribLevel(c.count!)}
                        className={`cal-cell ${future ? "cal-future" : ""}`}
                        style={future ? undefined : { background: `var(--heat-${contribLevel(c.count!)})` }}
                        title={label(i) || undefined}
                        onFocus={() => {
                          if (future) return;
                          setActive(i);
                          setAnnounce(label(i));
                        }}
                        onKeyDown={(e) => onKey(e, i)}
                      />
                    );
                  })}
                </div>
              ))}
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
}
