import { useMemo, useState } from "react";
import type { Point, SeriesPoint } from "../../lib/api";
import { agentStyle, byStackOrder } from "../../lib/agents";
import { movingAverage7 } from "../../lib/chart";
import { dailyStats } from "../../lib/daily";
import { fmt, modelName } from "../../lib/format";
import { t } from "../../lib/i18n";
import { buckets, stackSeries } from "../../lib/series";
import type { DashboardPart } from "../../lib/useData";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Kpi, Segmented, Switch } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { StackedArea } from "../../components/charts";
import type { ScreenProps } from "../../app/App";
import { Partial, partialNote, ScreenHeader, useDashboard } from "../common";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["summary", "daily", "dailyByAgent", "dailyByModel"] as const;
type Data = DashboardPart<(typeof SECTIONS)[number]>;

type StackBy = "agent" | "model";
const MAX_MODELS = 6;
const catColor = (i: number) => `var(--cat-${(i % 8) + 1})`;

interface DayRow {
  ts: number;
  point: Point | null;
}

function useDays(d: Data, filter: { from?: number; to?: number }) {
  return useMemo(() => {
    const starts = buckets(filter, "day", d.daily.map((p) => p.ts), Date.now());
    const byDay = new Map(d.daily.map((p) => [new Date(p.ts).setHours(0, 0, 0, 0), p]));
    return starts.map((ts): DayRow => ({ ts, point: byDay.get(ts) ?? null }));
  }, [d.daily, filter]);
}

const cost = (r: DayRow) => r.point?.costUsd ?? 0;
const isEmptyDay = (r: DayRow) => cost(r) === 0 && (r.point?.calls ?? 0) === 0;

const columns = memoLast((): Column<DayRow>[] => [
  {
    key: "date",
    label: t("Fecha"),
    sortValue: (r) => r.ts,
    render: (r) => (
      <>
        {fmt.day(r.ts)} <span className="weekday">· {fmt.weekday(r.ts)}</span>
      </>
    ),
  },
  { key: "cost", label: t("Coste"), align: "right", sortValue: cost, render: (r) => <span className="cost">{fmt.usd(cost(r))}</span> },
  { key: "sessions", label: t("Sesiones"), align: "right", sortValue: (r) => r.point?.sessions ?? 0, render: (r) => fmt.int(r.point?.sessions ?? 0) },
  { key: "calls", label: t("Llamadas"), align: "right", sortValue: (r) => r.point?.calls ?? 0, render: (r) => fmt.int(r.point?.calls ?? 0) },
  { key: "in", label: t("Tokens entrada"), align: "right", sortValue: (r) => r.point?.inputTokens ?? 0, render: (r) => fmt.tokens(r.point?.inputTokens ?? 0) },
  { key: "out", label: t("Tokens salida"), align: "right", sortValue: (r) => r.point?.outputTokens ?? 0, render: (r) => fmt.tokens(r.point?.outputTokens ?? 0) },
  {
    key: "cache",
    label: t("Acierto caché"),
    align: "right",
    render: (r) => {
      const p = r.point;
      const total = p ? p.inputTokens + p.cacheRead + p.cacheWrite : 0;
      return total ? fmt.pct(p!.cacheRead / total) : "—";
    },
  },
]);

function Content({ d, filter, dailyBudget, unpriced }: { d: Data; filter: { from?: number; to?: number }; dailyBudget: number | null; unpriced: string[] }) {
  const [stackBy, setStackBy] = useState<StackBy>("agent");
  const [day, setDay] = useState<number | null>(null);
  const [showEmpty, setShowEmpty] = useState(false);
  const days = useDays(d, filter);
  const costs = days.map(cost);
  const stats = dailyStats(costs, dailyBudget);
  const avg = movingAverage7(costs);
  const series: SeriesPoint[] = stackBy === "agent" ? d.dailyByAgent : d.dailyByModel;
  const bars = useMemo(
    () =>
      stackSeries(
        series.map((p) => (stackBy === "model" ? { ...p, label: modelName(p.label) } : p)),
        days.map((x) => x.ts),
        "day",
        stackBy === "agent"
          ? { order: byStackOrder, color: (k) => agentStyle(k).color, label: fmt.day }
          : { order: () => 0, color: (_, i) => catColor(i), label: fmt.day, max: MAX_MODELS, restLabel: t("Resto"), restColor: "var(--chart-neutral)" },
      ),
    [series, days, stackBy],
  );
  const lastDay = days.at(-1)?.ts ?? Date.now();
  const monthStart = new Date(lastDay).setDate(1);
  const rows = useMemo(
    () => [...days].reverse().filter((r) => (day === null ? r.ts >= monthStart && (showEmpty || !isEmptyDay(r)) : r.ts === day)),
    [days, day, showEmpty, monthStart],
  );
  const max = stats.maxIndex >= 0 ? days[stats.maxIndex] : null;
  return (
    <>
      <div className="kpis">
        <Kpi highlight label={t("Total del periodo")} value={fmt.usd(stats.total)} partial={partialNote(unpriced)} />
        <Kpi label={t("Media diaria")} value={fmt.usd(stats.mean)} sub={t("Mediana: {x}", { x: fmt.usd(stats.median) })} />
        <Kpi label={t("Día más caro")} value={max ? fmt.usd(cost(max)) : "—"} sub={max ? fmt.day(max.ts) : undefined} />
        <Kpi
          label={t("Días sobre el presupuesto diario")}
          value={stats.overBudget === null ? "—" : fmt.int(stats.overBudget)}
          sub={dailyBudget ? t("Presupuesto diario: {x}", { x: fmt.usd(dailyBudget) }) : t("Sin presupuesto diario")}
        />
      </div>
      <Card
        title={t("Coste por día")}
        actions={
          <Segmented<StackBy>
            label={t("Apilar por")}
            value={stackBy}
            onChange={setStackBy}
            options={[
              { value: "agent", label: t("Agente") },
              { value: "model", label: t("Modelo") },
            ]}
          />
        }
      >
        <StackedArea
          bars={bars}
          ariaLabel={t("Coste por día")}
          format={fmt.usd}
          axisFormat={fmt.usdAxis}
          lines={[{ key: "avg", label: t("Media móvil 7 días"), values: avg }]}
          threshold={dailyBudget ? { value: dailyBudget, label: t("Presupuesto diario") } : undefined}
          onBarClick={(i) => setDay((d) => (d === days[i].ts ? null : days[i].ts))}
          selected={day === null ? null : days.findIndex((x) => x.ts === day)}
          keyHint={t("Flechas para cambiar de día; Intro o Espacio para filtrar")}
          tooltipExtra={(i) => t("Media 7 días: {x} · Clic o Intro para filtrar", { x: fmt.usd(avg[i] ?? 0) })}
        />
        <div className="legend">
          {(bars[0]?.segments ?? []).map((s) => (
            <span key={s.key} className="legend-item">
              <span className="legend-swatch" style={{ background: s.color }} />
              {s.label}
            </span>
          ))}
          <span className="legend-item">
            <span className="legend-line" />
            {t("Media móvil 7 días")}
          </span>
          {dailyBudget ? (
            <span className="legend-item">
              <span className="legend-threshold" />
              {t("Presupuesto diario")}
            </span>
          ) : null}
        </div>
      </Card>
      <Card
        title={t("Por día · {mes}", { mes: fmt.monthYearLong(lastDay) })}
        actions={
          <>
            {day !== null && (
              <span className="filter-note">
                {t("Filtrado por día: {dia}", { dia: fmt.day(day) })}
                <button type="button" className="btn btn-ghost btn-sm" onClick={() => setDay(null)}>
                  {t("Quitar filtro")}
                </button>
              </span>
            )}
            <Switch label={t("Mostrar días sin gasto")} checked={showEmpty} onChange={setShowEmpty} />
          </>
        }
      >
        {rows.length ? (
          <DataTable rows={rows} columns={columns()} rowKey={(r) => String(r.ts)} minWidth={860} />
        ) : (
          <EmptyState title={t("Sin gasto en el periodo")} text={t("Activa «Mostrar días sin gasto» para ver todos los días.")} />
        )}
      </Card>
    </>
  );
}

export function Daily({ nav, settings }: ScreenProps) {
  const { snap, retry, filter } = useDashboard(SECTIONS);
  const d = snap.data;
  return (
    <>
      <ScreenHeader id="daily" />
      <Partial unpriced={d?.summary.unpricedModels} nav={nav} />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : (
        <Content d={d} filter={filter} dailyBudget={settings?.dailyBudget ?? null} unpriced={d.summary.unpricedModels} />
      )}
    </>
  );
}
