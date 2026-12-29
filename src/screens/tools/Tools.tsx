import { api, type AgentRow, type BreakdownRow, type Filter } from "../../lib/api";
import { fmt } from "../../lib/format";
import { t } from "../../lib/i18n";
import { filterKey, useQuery } from "../../lib/query";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Kpi, Monogram } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["tools", "summary"] as const;

export const HIGH_ERROR_RATE = 0.1;
export const errorRate = (r: { calls: number; errors: number }) => (r.calls ? r.errors / r.calls : 0);
export const pct1 = (x: number) => `${(x * 100).toFixed(1)}%`;

/** Tasa de error, en color de error por encima del 10 %. */
export const RateCell = ({ r }: { r: BreakdownRow }) => <span className={errorRate(r) > HIGH_ERROR_RATE ? "text-error" : undefined}>{pct1(errorRate(r))}</span>;

/** Barra de llamadas correctas frente a errores. */
export function RateBar({ r }: { r: BreakdownRow }) {
  const err = Math.round(errorRate(r) * 100);
  return (
    <span className="rate-bar" title={t("{ok} correctas · {err} errores", { ok: fmt.int(r.calls - r.errors), err: fmt.int(r.errors) })}>
      <span className="rate-ok" style={{ width: `${100 - err}%` }} />
      <span className="rate-err" style={{ width: `${err}%` }} />
    </span>
  );
}

/** Agentes que usan cada herramienta, en el orden de la lista de agentes. */
function useAgentsPerTool(filter: Filter, agents: AgentRow[]) {
  const visible = agents.filter((a) => !filter.agents || filter.agents.includes(a.id));
  const scope = { ...filter, agents: visible.map((a) => a.id) };
  return useQuery("agents_per_tool", filterKey(scope), async () => {
    const out: Record<string, AgentRow[]> = Object.create(null);
    if (!visible.length) return out;
    const categories = await api.categoriesByAgent(scope, "tool");
    for (const agent of visible) {
      for (const tool of categories[agent.id] ?? []) (out[tool] ??= []).push(agent);
    }
    return out;
  });
}

/** Columnas recordadas mientras no cambien sus argumentos ni el idioma. */
const columns = memoLast(buildColumns);

function buildColumns(perTool: Record<string, AgentRow[]> | undefined): Column<BreakdownRow>[] {
  return [
    { key: "tool", label: t("Herramienta"), sortValue: (r) => r.label, render: (r) => <span className="mono">{r.label}</span> },
    {
      key: "agents",
      label: t("Agentes"),
      render: (r) => (
        <span className="monos">
          {(perTool?.[r.key] ?? []).map((a) => (
            <Monogram key={a.id} agentId={a.id} name={a.name} />
          ))}
        </span>
      ),
    },
    { key: "calls", label: t("Llamadas"), align: "right", sortValue: (r) => r.calls, render: (r) => fmt.int(r.calls) },
    { key: "errors", label: t("Errores"), align: "right", sortValue: (r) => r.errors, render: (r) => fmt.int(r.errors) },
    { key: "rate", label: t("Tasa de error"), align: "right", sortValue: errorRate, render: (r) => <RateCell r={r} /> },
    { key: "bar", label: t("Correctas / errores"), render: (r) => <RateBar r={r} /> },
  ];
}

export function Tools(_: ScreenProps) {
  const { snap, retry, filter, agents } = useDashboard(SECTIONS);
  const perTool = useAgentsPerTool(filter, agents);
  const d = snap.data;
  const rows = d?.tools ?? [];
  const calls = rows.reduce((a, r) => a + r.calls, 0);
  const errors = rows.reduce((a, r) => a + r.errors, 0);
  const sessions = d?.summary.sessions ?? 0;
  return (
    <>
      <ScreenHeader id="tools" />
      {snap.error && !d ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !d ? (
        <Skeleton height={420} />
      ) : (
        <>
          <div className="kpis">
            <Kpi label={t("Llamadas")} value={fmt.int(calls)} sub={t("{x} por sesión", { x: (sessions ? calls / sessions : 0).toFixed(1) })} />
            <Kpi label={t("Errores")} value={fmt.int(errors)} sub={pct1(calls ? errors / calls : 0)} />
            <Kpi label={t("Herramientas distintas")} value={fmt.int(rows.length)} />
            <Kpi label={t("Por encima del 10 % de error")} value={fmt.int(rows.filter((r) => errorRate(r) > HIGH_ERROR_RATE).length)} />
          </div>
          <Card title={t("Herramientas")}>
            <DataTable rows={rows} columns={columns(perTool.data)} rowKey={(r) => r.key} defaultSort={{ key: "calls", desc: true }} minWidth={860} />
          </Card>
        </>
      )}
    </>
  );
}
