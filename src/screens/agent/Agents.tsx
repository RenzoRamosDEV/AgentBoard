import { api, type AgentRow, type BreakdownRow, type Filter, type SeriesPoint } from "../../lib/api";
import { agentStyle } from "../../lib/agents";
import { filterStore, useFilterState } from "../../lib/filterStore";
import { fmt, modelName } from "../../lib/format";
import { buckets, stackSeries } from "../../lib/series";
import { t } from "../../lib/i18n";
import { filterKey, useQuery } from "../../lib/query";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Monogram } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { Sparkline } from "../../components/charts";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader, useDashboard } from "../common";
import { memoLast } from "../../lib/memoLast";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["agents", "dailyByAgent"] as const;

const rate = (r: BreakdownRow) => (r.calls ? r.errors / r.calls : 0);
const share = (cost: number, total: number) => (total > 0 ? cost / total : 0);

/** Modelos de cada agente presente en la comparativa. */
function useModelsPerAgent(filter: Filter, ids: string[]) {
  const scope = { ...filter, agents: ids };
  const key = filterKey(scope);
  return useQuery<Record<string, string[]>>("model_names_per_agent", key, async () => {
    if (!ids.length) return {};
    const groups = await api.categoriesByAgent(scope, "model");
    return Object.fromEntries(Object.entries(groups).map(([id, models]) => [id, models.map(modelName)]));
  });
}

/** Gasto de cada día del periodo por agente, con los días sin gasto a cero. */
function dailyCostByAgent(points: SeriesPoint[], range: { from?: number; to?: number }): Map<string, number[]> {
  const starts = buckets(range, "day", points.map((p) => p.ts), Date.now());
  const days = stackSeries(points, starts, "day", { order: () => 0, color: () => "", label: String });
  const out = new Map<string, number[]>();
  days.forEach((d, i) =>
    d.segments.forEach((s) => {
      const values = out.get(s.key) ?? starts.map(() => 0);
      values[i] = s.value;
      out.set(s.key, values);
    }),
  );
  return out;
}

function AgentCard({ agent, row, total, hidden, daily }: { agent: AgentRow; row: BreakdownRow | undefined; total: number; hidden: boolean; daily: number[] }) {
  return (
    <section className={hidden ? "card agent-card agent-card-off" : "card agent-card"}>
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
        <>
          <div className="agent-card-figure">
            <span className="agent-card-cost">{fmt.usd(row?.costUsd ?? 0)}</span>
            <span className="muted">{t("{pct} del total", { pct: fmt.pct(share(row?.costUsd ?? 0, total)) })}</span>
          </div>
          <Sparkline className="agent-spark" values={daily} color={agentStyle(agent.id).color} width={220} height={40} />
          <dl className="facts agent-facts">
            <div>
              <dt>{t("Llamadas")}</dt>
              <dd>{fmt.int(row?.calls ?? 0)}</dd>
            </div>
            <div>
              <dt>{t("Sesiones")}</dt>
              <dd>{fmt.int(row?.sessions ?? 0)}</dd>
            </div>
            <div>
              <dt>{t("Acierto de caché")}</dt>
              <dd>{fmt.pct(row?.cacheHit ?? 0)}</dd>
            </div>
            <div>
              <dt>{t("Errores")}</dt>
              <dd>{fmt.int(row?.errors ?? 0)}</dd>
            </div>
          </dl>
        </>
      )}
    </section>
  );
}

function SpendSplit({ rows, total }: { rows: BreakdownRow[]; total: number }) {
  return (
    <section className="card agent-split">
      <div className="agent-split-head">
        <span>{t("Reparto del gasto")}</span>
        <span>{fmt.usd(total)}</span>
      </div>
      <div className="seg-bar" role="img" aria-label={t("Reparto del gasto por agente")}>
        {rows
          .filter((r) => r.costUsd > 0)
          .sort((a, b) => b.costUsd - a.costUsd)
          .map((r) => (
            <div key={r.key} title={`${r.label} · ${fmt.usd(r.costUsd)}`} style={{ width: `${(share(r.costUsd, total) * 100).toFixed(2)}%`, background: agentStyle(r.key).color }} />
          ))}
      </div>
    </section>
  );
}

/**
 * Modelos del agente: ninguno si no figura y desconocidos (`undefined`) mientras cargan o si el
 * dato no es una lista (p. ej. uno de otra forma que siga en la caché tras recargar en caliente).
 */
function modelsOf(models: Record<string, unknown> | undefined, agent: string): string[] | undefined {
  if (!models) return undefined;
  const value = models[agent];
  if (value === undefined) return [];
  return Array.isArray(value) ? value : undefined;
}

function ModelList({ names }: { names: string[] | undefined }) {
  const text = names ? names.join(", ") : "…";
  return (
    <span className="mono muted ellipsis agent-models" title={text}>
      {text}
    </span>
  );
}

/** Columnas recordadas mientras no cambien sus argumentos ni el idioma. */
const comparison = memoLast(buildComparison);

function buildComparison(total: number, models: Record<string, string[]> | undefined): Column<BreakdownRow>[] {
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
    { key: "share", label: t("% del total"), align: "right", sortValue: (r) => r.costUsd, render: (r) => fmt.pct(share(r.costUsd, total)) },
    { key: "sessions", label: t("Sesiones"), align: "right", sortValue: (r) => r.sessions, render: (r) => fmt.int(r.sessions) },
    { key: "calls", label: t("Llamadas"), align: "right", sortValue: (r) => r.calls, render: (r) => fmt.int(r.calls) },
    { key: "perSession", label: t("$/sesión"), align: "right", sortValue: (r) => (r.sessions ? r.costUsd / r.sessions : 0), render: (r) => fmt.usd(r.sessions ? r.costUsd / r.sessions : 0) },
    { key: "cache", label: t("Caché"), align: "right", sortValue: (r) => r.cacheHit, render: (r) => fmt.pct(r.cacheHit) },
    { key: "errors", label: t("Errores"), align: "right", sortValue: rate, render: (r) => fmt.pct(rate(r)) },
    { key: "models", label: t("Modelos"), sortValue: (r) => modelsOf(models, r.key)?.length ?? 0, render: (r) => <ModelList names={modelsOf(models, r.key)} /> },
  ];
}

export function Agents(_: ScreenProps) {
  const { snap, retry, filter, agents } = useDashboard(SECTIONS);
  const hidden = useFilterState((s) => s.hiddenAgents);
  const rows = snap.data?.agents ?? [];
  const models = useModelsPerAgent(filter, rows.map((r) => r.key));
  const total = rows.reduce((a, r) => a + r.costUsd, 0);
  const byId = new Map(rows.map((r) => [r.key, r]));
  const sum = (f: (r: BreakdownRow) => number) => rows.reduce((a, r) => a + f(r), 0);
  const sessions = sum((r) => r.sessions);
  const calls = sum((r) => r.calls);
  const daily = dailyCostByAgent(snap.data?.dailyByAgent ?? [], filter);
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
          <SpendSplit rows={rows} total={total} />
          <div className="agent-cards">
            {agents.map((a) => (
              <AgentCard key={a.id} agent={a} row={byId.get(a.id)} total={total} hidden={hidden.has(a.id)} daily={daily.get(a.id) ?? []} />
            ))}
          </div>
          <Card title={t("Comparativa")} subtitle={t("Mismas métricas, una fila por agente")}>
            <DataTable
              rows={rows}
              columns={comparison(total, models.data)}
              rowKey={(r) => r.key}
              defaultSort={{ key: "cost", desc: true }}
              minWidth={900}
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
