import type { BreakdownRow } from "../../lib/api";
import { fmt } from "../../lib/format";
import { t } from "../../lib/i18n";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Kpi } from "../../components/controls";
import { Meter } from "../../components/charts";
import { DataTable, type Column } from "../../components/table";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";
import { pct1 } from "../tools/Tools";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["skills", "summary"] as const;

const columns = memoLast((maxCalls: number): Column<BreakdownRow>[] => [
  {
    key: "name",
    label: t("Nombre"),
    sortValue: (r) => r.label,
    render: (r) => (
      <span className="name-meter">
        <span className="mono">{r.label}</span>
        <Meter value={r.calls} max={maxCalls} tone="neutral" height={3} />
      </span>
    ),
  },
  { key: "calls", label: t("Invocaciones"), align: "right", sortValue: (r) => r.calls, render: (r) => fmt.int(r.calls) },
  { key: "cost", label: t("Coste"), align: "right", sortValue: (r) => r.costUsd, render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
  { key: "sessions", label: t("Sesiones"), align: "right", sortValue: (r) => r.sessions, render: (r) => fmt.int(r.sessions) },
  { key: "errors", label: t("Errores"), align: "right", sortValue: (r) => r.errors, render: (r) => fmt.int(r.errors) },
]);

function Table({ title, rows, empty }: { title: string; rows: BreakdownRow[]; empty: string }) {
  return (
    <Card title={title}>
      {rows.length ? <DataTable rows={rows} columns={columns(Math.max(0, ...rows.map((r) => r.calls)))} rowKey={(r) => r.key} defaultSort={{ key: "calls", desc: true }} minWidth={560} /> : <p className="note">{empty}</p>}
    </Card>
  );
}

export function Skills(_: ScreenProps) {
  const { snap, retry } = useDashboard(SECTIONS);
  const d = snap.data;
  const skills = (d?.skills ?? []).filter((r) => r.kind !== "subagent");
  const subagents = (d?.skills ?? []).filter((r) => r.kind === "subagent");
  const sum = (rows: BreakdownRow[], f: (r: BreakdownRow) => number) => rows.reduce((a, r) => a + f(r), 0);
  const total = d?.summary.costUsd ?? 0;
  const share = (cost: number) => t("{x} del gasto", { x: pct1(total > 0 ? cost / total : 0) });
  const skillCost = sum(skills, (r) => r.costUsd);
  const subCost = sum(subagents, (r) => r.costUsd);
  return (
    <>
      <ScreenHeader id="skills" />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : (
        <>
          <div className="kpis">
            <Kpi label={t("Invocaciones de skills")} value={fmt.int(sum(skills, (r) => r.calls))} />
            <Kpi label={t("Coste en skills")} value={fmt.usd(skillCost)} sub={share(skillCost)} />
            <Kpi label={t("Subagentes lanzados")} value={fmt.int(sum(subagents, (r) => r.calls))} />
            <Kpi label={t("Coste en subagentes")} value={fmt.usd(subCost)} sub={share(subCost)} />
          </div>
          <div className="row row-wide">
            <Table title={t("Skills")} rows={skills} empty={t("Sin skills en el periodo")} />
            <Table title={t("Subagentes")} rows={subagents} empty={t("Sin subagentes en el periodo")} />
          </div>
        </>
      )}
    </>
  );
}
