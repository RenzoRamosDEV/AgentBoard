import { api, type AgentRow, type BreakdownRow, type Filter } from "../../lib/api";
import { agentStyle } from "../../lib/agents";
import { filterStore, useFilterState } from "../../lib/filterStore";
import { fmt } from "../../lib/format";
import { t } from "../../lib/i18n";
import { filterKey, useQuery } from "../../lib/query";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Monogram } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { HBars } from "../../components/charts/index";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";

const rate = (r: BreakdownRow) => (r.calls ? r.errors / r.calls : 0);

/** Número de modelos de cada agente (una consulta por agente, en paralelo). */
function useModelsPerAgent(filter: Filter, ids: string[]) {
  const key = `${filterKey(filter)}|${ids.join(",")}`;
  return useQuery<Record<string, number>>("models_per_agent", key, async () => {
    const counts = await Promise.all(ids.map((id) => api.breakdown({ ...filter, agents: [id] }, "model").then((rows) => [id, rows.length] as const)));
    return Object.fromEntries(counts);
  });
}

function AgentCard({ agent, row, total, hidden }: { agent: AgentRow; row: BreakdownRow | undefined; total: number; hidden: boolean }) {
  return (
    <section className="card agent-card">
      <header className="agent-card-head">
        <Monogram agentId={agent.id} name={agent.name} size={28} />
        <div className="card-titles">
          <h2 className="card-title">{agent.name}</h2>
          <p className="card-subtitle mono ellipsis" title={agent.logRoot}>
            {agent.logRoot}
          </p>
        </div>
      </header>
      {hidden ? (
        <div className="agent-excluded">
          <p className="note">{t("Excluido por el filtro de agentes")}</p>
          <button type="button" className="btn btn-sm" onClick={() => filterStore.toggleAgent(agent.id)}>
            {t("Incluir")}
          </button>
        </div>
      ) : (
        <dl className="facts">
          <div>
            <dt>{t("Coste")}</dt>
            <dd className="accent">{fmt.usd(row?.costUsd ?? 0)}</dd>
          </div>
          <div>
            <dt>{t("% del total")}</dt>
            <dd>{fmt.pct(total > 0 ? (row?.costUsd ?? 0) / total : 0)}</dd>
          </div>
          <div>
            <dt>{t("Llamadas")}</dt>
            <dd>{fmt.int(row?.calls ?? 0)}</dd>
          </div>
          <div>
            <dt>{t("Sesiones")}</dt>
            <dd>{fmt.int(row?.sessions ?? 0)}</dd>
          </div>
          <div>
            <dt>{t("Caché")}</dt>
            <dd>{fmt.pct(row?.cacheHit ?? 0)}</dd>
          </div>
          <div>
            <dt>{t("Errores")}</dt>
            <dd>{fmt.int(row?.errors ?? 0)}</dd>
          </div>
        </dl>
      )}
    </section>
  );
}

function comparison(total: number, models: Record<string, number> | undefined): Column<BreakdownRow>[] {
  return [
    {
      key: "agent",
      label: t("Agente"),
      sortValue: (r) => r.label,
      render: (r) => (
        <span className="cell-icon">
          <Monogram agentId={r.key} name={r.label} />
          {r.label}
        </span>
      ),
    },
    { key: "cost", label: t("Coste"), align: "right", sortValue: (r) => r.costUsd, render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
    { key: "share", label: t("% del total"), align: "right", sortValue: (r) => r.costUsd, render: (r) => fmt.pct(total > 0 ? r.costUsd / total : 0) },
    { key: "sessions", label: t("Sesiones"), align: "right", sortValue: (r) => r.sessions, render: (r) => fmt.int(r.sessions) },
    { key: "calls", label: t("Llamadas"), align: "right", sortValue: (r) => r.calls, render: (r) => fmt.int(r.calls) },
    { key: "perSession", label: t("$/sesión"), align: "right", sortValue: (r) => (r.sessions ? r.costUsd / r.sessions : 0), render: (r) => fmt.usd(r.sessions ? r.costUsd / r.sessions : 0) },
    { key: "cache", label: t("Caché"), align: "right", sortValue: (r) => r.cacheHit, render: (r) => fmt.pct(r.cacheHit) },
    { key: "errors", label: t("Errores"), align: "right", sortValue: rate, render: (r) => fmt.pct(rate(r)) },
    { key: "models", label: t("Modelos"), align: "right", sortValue: (r) => models?.[r.key] ?? 0, render: (r) => (models ? fmt.int(models[r.key] ?? 0) : "…") },
  ];
}

export function Agents(_: ScreenProps) {
  const { snap, retry, filter, agents } = useDashboard();
  const hidden = useFilterState((s) => s.hiddenAgents);
  const rows = snap.data?.agents ?? [];
  const models = useModelsPerAgent(filter, rows.map((r) => r.key));
  const total = rows.reduce((a, r) => a + r.costUsd, 0);
  const byId = new Map(rows.map((r) => [r.key, r]));
  const sum = (f: (r: BreakdownRow) => number) => rows.reduce((a, r) => a + f(r), 0);
  const sessions = sum((r) => r.sessions);
  const calls = sum((r) => r.calls);
  return (
    <>
      <ScreenHeader id="agent" />
      {snap.error && !snap.data ? (
        <Card>
          <ErrorState message={snap.error} retry={retry} />
        </Card>
      ) : !snap.data ? (
        <Skeleton height={360} />
      ) : (
        <>
          <Card title={t("Reparto del gasto {total}", { total: fmt.usd(total) })}>
            <HBars
              ariaLabel={t("Reparto del gasto por agente")}
              items={[...rows]
                .sort((a, b) => b.costUsd - a.costUsd)
                .map((r) => ({ key: r.key, label: r.label, value: r.costUsd, text: `${fmt.usd(r.costUsd)} · ${fmt.pct(total > 0 ? r.costUsd / total : 0)}`, color: agentStyle(r.key).color, lead: <Monogram agentId={r.key} name={r.label} /> }))}
            />
          </Card>
          <div className="agent-cards">
            {agents.map((a) => (
              <AgentCard key={a.id} agent={a} row={byId.get(a.id)} total={total} hidden={hidden.has(a.id)} />
            ))}
          </div>
          <Card title={t("Comparativa")}>
            <DataTable
              rows={rows}
              columns={comparison(total, models.data)}
              rowKey={(r) => r.key}
              defaultSort={{ key: "cost", desc: true }}
              minWidth={980}
              totals={{
                agent: t("Total"),
                cost: fmt.usd(total),
                share: fmt.pct(total > 0 ? 1 : 0),
                sessions: fmt.int(sessions),
                calls: fmt.int(calls),
                perSession: fmt.usd(sessions ? total / sessions : 0),
                errors: fmt.pct(calls ? sum((r) => r.errors) / calls : 0),
              }}
            />
          </Card>
        </>
      )}
    </>
  );
}
