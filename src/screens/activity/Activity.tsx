import { useMemo } from "react";
import type { ActivityDay, ActivityRow } from "../../lib/api";
import { activityLabel, fmt } from "../../lib/format";
import { getLang, t } from "../../lib/i18n";
import { heatTicks } from "../../lib/calendar";
import { buckets } from "../../lib/series";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { DataTable, type Column } from "../../components/table";
import { Heatmap } from "../../components/charts";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["activity", "activityDaily"] as const;

/** Más de estos días (o Todo) se agrupa por semanas. */
const WEEKLY_AFTER_DAYS = 90;

/** Lunes (00:00 local) de la semana de `ts`. */
export function weekStart(ts: number): number {
  const d = new Date(ts);
  const back = (d.getDay() + 6) % 7;
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() - back).getTime();
}

const label = (key: string) => t(activityLabel(key));
const pct = (x: number) => `${(x * 100).toFixed(1)}%`;

function columns(total: number): Column<ActivityRow>[] {
  return [
    { key: "activity", label: t("Actividad"), sortValue: (r) => label(r.key), render: (r) => label(r.key) },
    {
      key: "cost",
      label: t("Coste"),
      align: "right",
      sortValue: (r) => r.costUsd,
      render: (r) => (
        <>
          <span className="cost">{fmt.usd(r.costUsd)}</span> <span className="muted">{pct(total > 0 ? r.costUsd / total : 0)}</span>
        </>
      ),
    },
    { key: "turns", label: t("Turnos"), align: "right", sortValue: (r) => r.turns, render: (r) => fmt.int(r.turns) },
    { key: "perTurn", label: t("$/turno"), align: "right", sortValue: (r) => (r.turns ? r.costUsd / r.turns : 0), render: (r) => fmt.usd(r.turns ? r.costUsd / r.turns : 0) },
    { key: "edit", label: t("Turnos de edición"), align: "right", sortValue: (r) => r.editTurns, render: (r) => fmt.int(r.editTurns) },
    { key: "oneShot", label: t("A la primera"), align: "right", sortValue: (r) => r.oneShot ?? -1, render: (r) => (r.oneShot == null ? "—" : pct(r.oneShot)) },
  ];
}

function HeatCard({ days, range, weekly }: { days: ActivityDay[]; range: { from?: number; to?: number }; weekly: boolean }) {
  const grid = useMemo(() => {
    const bucketOf = (ts: number) => (weekly ? weekStart(ts) : new Date(ts).setHours(0, 0, 0, 0));
    const starts = buckets(range, "day", days.map((d) => d.ts), Date.now());
    const cols = [...new Set(starts.map(bucketOf))];
    const values = new Map<string, number>();
    for (const d of days) {
      const k = `${d.activity}|${bucketOf(d.ts)}`;
      values.set(k, (values.get(k) ?? 0) + d.costUsd);
    }
    const totals = new Map<string, number>();
    for (const d of days) totals.set(d.activity, (totals.get(d.activity) ?? 0) + d.costUsd);
    const rows = [...totals.keys()].sort((a, b) => totals.get(b)! - totals.get(a)!);
    return { cols, rows, values };
  }, [days, range, weekly]);
  const ticks = new Map(heatTicks(grid.cols, weekly, getLang()).map((x) => [x.col, x.label]));
  const name = weekly ? t("Actividad por semana") : t("Actividad por día");
  return (
    <Card title={name}>
      <Heatmap
        ariaLabel={name}
        rows={grid.rows.map((k) => ({ key: k, label: label(k) }))}
        cols={grid.cols.map((ts, i) => ({ key: String(ts), label: weekly ? t("semana del {dia}", { dia: fmt.day(ts) }) : fmt.day(ts), tick: ticks.get(i) }))}
        value={(r, c) => grid.values.get(`${r}|${c}`) ?? 0}
        format={fmt.usd}
      />
    </Card>
  );
}

export function Activity(_: ScreenProps) {
  const { snap, retry, filter, period } = useDashboard(SECTIONS);
  const d = snap.data;
  const days = filter.from === undefined ? Infinity : ((filter.to ?? Date.now()) - filter.from) / 864e5;
  const weekly = period.kind === "all" || days > WEEKLY_AFTER_DAYS;
  const total = d ? d.activity.activities.reduce((a, r) => a + r.costUsd, 0) : 0;
  return (
    <>
      <ScreenHeader id="activity" />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : (
        <>
          <Card title={t("Actividades")}>
            <DataTable rows={d.activity.activities} columns={columns(total)} rowKey={(r) => r.key} defaultSort={{ key: "cost", desc: true }} minWidth={760} />
          </Card>
          <HeatCard days={d.activityDaily} range={filter} weekly={weekly} />
        </>
      )}
    </>
  );
}
