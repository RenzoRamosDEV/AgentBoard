import { useState } from "react";
import type { BreakdownRow } from "../../lib/api";
import { fmt } from "../../lib/format";
import { t } from "../../lib/i18n";
import { normalize } from "../../lib/palette";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { DataTable, type Column } from "../../components/table";
import { Meter } from "../../components/charts";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";
import { errorRate, RateCell } from "../tools/Tools";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["commands"] as const;

const columns = memoLast((maxCalls: number): Column<BreakdownRow>[] => [
  { key: "command", label: t("Comando"), sortValue: (r) => r.label, render: (r) => <span className="mono">{`$ ${r.label}`}</span> },
  {
    key: "calls",
    label: t("Llamadas"),
    sortValue: (r) => r.calls,
    render: (r) => (
      <span className="meter-cell">
        <span>{fmt.int(r.calls)}</span>
        <Meter value={r.calls} max={maxCalls} tone="neutral" />
      </span>
    ),
  },
  { key: "errors", label: t("Errores"), align: "right", sortValue: (r) => r.errors, render: (r) => fmt.int(r.errors) },
  { key: "rate", label: t("Tasa de error"), align: "right", sortValue: errorRate, render: (r) => <RateCell r={r} /> },
  { key: "cost", label: t("Coste asociado"), align: "right", sortValue: (r) => r.costUsd, render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
]);

export function Shell(_: ScreenProps) {
  const { snap, retry } = useDashboard(SECTIONS);
  const [query, setQuery] = useState("");
  const d = snap.data;
  const q = normalize(query);
  const rows = (d?.commands ?? []).filter((r) => !q || normalize(r.label).includes(q));
  return (
    <>
      <ScreenHeader id="shell" />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : (
        <Card
          title={t("Comandos")}
          actions={<input type="search" className="input" aria-label={t("Buscar comando")} placeholder={t("Buscar comando")} value={query} onChange={(e) => setQuery(e.target.value)} />}
        >
          {rows.length === 0 && query ? (
            <EmptyState title={t("Ningún comando coincide con «{q}».", { q: query })} text={t("Prueba con otro nombre de comando.")} />
          ) : (
            <DataTable rows={rows} columns={columns(Math.max(0, ...rows.map((r) => r.calls)))} rowKey={(r) => r.key} defaultSort={{ key: "calls", desc: true }} minWidth={720} />
          )}
        </Card>
      )}
      <p className="note">{t("El coste asociado es el del turno en que se ejecutó cada comando, repartido entre los comandos de ese turno.")}</p>
    </>
  );
}
