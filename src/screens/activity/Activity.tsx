import type { ActivityRow } from "../../lib/api";
import { activityLabel, fmt } from "../../lib/format";
import { t } from "../../lib/i18n";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { DataTable, type Column } from "../../components/table";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["activity"] as const;

const label = (key: string) => t(activityLabel(key));
const pct = (x: number) => `${(x * 100).toFixed(1)}%`;

/** Columnas recordadas mientras no cambien sus argumentos ni el idioma. */
const columns = memoLast(buildColumns);

function buildColumns(total: number): Column<ActivityRow>[] {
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

export function Activity(_: ScreenProps) {
  const { snap, retry } = useDashboard(SECTIONS);
  const d = snap.data;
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
        <Card title={t("Actividades")}>
          <DataTable rows={d.activity.activities} columns={columns(total)} rowKey={(r) => r.key} defaultSort={{ key: "cost", desc: true }} minWidth={760} />
        </Card>
      )}
    </>
  );
}
