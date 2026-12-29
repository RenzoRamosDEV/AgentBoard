import type { BreakdownRow } from "../../lib/api";
import { fmt } from "../../lib/format";
import { t, tn } from "../../lib/i18n";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Kpi } from "../../components/controls";
import { Meter } from "../../components/charts";
import { DataTable, type Column } from "../../components/table";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";
import { errorRate, RateCell } from "../tools/Tools";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["mcp", "agents", "tools"] as const;

const toolsOf = (server: string, tools: BreakdownRow[]) => tools.filter((r) => r.key.startsWith(`mcp__${server}__`)).sort((a, b) => b.calls - a.calls);

const columns = memoLast((): Column<BreakdownRow>[] => [
  { key: "server", label: t("Servidor"), sortValue: (r) => r.label, render: (r) => <span className="mono">{r.label}</span> },
  { key: "calls", label: t("Llamadas"), align: "right", sortValue: (r) => r.calls, render: (r) => fmt.int(r.calls) },
  { key: "errors", label: t("Errores"), align: "right", sortValue: (r) => r.errors, render: (r) => fmt.int(r.errors) },
  { key: "rate", label: t("Tasa"), align: "right", sortValue: errorRate, render: (r) => <RateCell r={r} /> },
  { key: "cost", label: t("Coste"), align: "right", sortValue: (r) => r.costUsd, render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
  { key: "overhead", label: t("Sobrecarga"), align: "right", sortValue: (r) => r.overheadTokens, render: (r) => (r.overheadTokens ? fmt.tokens(r.overheadTokens) : "—") },
]);

function ToolList({ tools }: { tools: BreakdownRow[] }) {
  const max = tools[0]?.calls ?? 0;
  return (
    <ul className="tool-list">
      {tools.map((x) => (
        <li key={x.key}>
          <span className="mono ellipsis">{x.key}</span>
          <Meter value={x.calls} max={max} tone="neutral" height={5} />
          <span>{fmt.int(x.calls)}</span>
        </li>
      ))}
    </ul>
  );
}

export function Mcp(_: ScreenProps) {
  const { snap, retry } = useDashboard(SECTIONS);
  const d = snap.data;
  const rows = d?.mcp ?? [];
  const sum = (f: (r: BreakdownRow) => number) => rows.reduce((a, r) => a + f(r), 0);
  return (
    <>
      <ScreenHeader id="mcp" meta={d ? `${tn(rows.length, "{n} servidor", "{n} servidores")} · ${tn(d.agents.length, "{n} agente", "{n} agentes")}` : undefined} />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : (
        <>
          <div className="kpis">
            <Kpi label={t("Llamadas MCP")} value={fmt.int(sum((r) => r.calls))} sub={tn(sum((r) => r.errors), "{n} error", "{n} errores", { n: fmt.int(sum((r) => r.errors)) })} />
            <Kpi highlight label={t("Coste asociado")} value={fmt.usd(sum((r) => r.costUsd))} />
            <Kpi label={t("Sobrecarga de contexto")} value={fmt.tokens(sum((r) => r.overheadTokens))} sub={t("tokens por sesión")} />
            <Kpi label={t("Coste de la sobrecarga")} value="—" sub={t("sin estimación de precio")} />
          </div>
          <Card title={t("Servidores")}>
            <DataTable
              rows={rows}
              columns={columns()}
              rowKey={(r) => r.key}
              defaultSort={{ key: "calls", desc: true }}
              minWidth={760}
              expand={(r) => <ToolList tools={toolsOf(r.key, d.tools)} />}
            />
          </Card>
          <p className="note">{t("La sobrecarga son los tokens de contexto con los que arranca cada sesión por tener el servidor conectado, se use o no.")}</p>
        </>
      )}
    </>
  );
}
