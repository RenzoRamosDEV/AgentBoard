import { useMemo, useState } from "react";
import { api, type ProjectDetail as Detail, type SessionRow, type SessionSort, type ToolStat } from "../../lib/api";
import { useFilter } from "../../lib/filterStore";
import { activityLabel, fmt, modelName } from "../../lib/format";
import { t, tn } from "../../lib/i18n";
import { PERIODS, type Period } from "../../lib/period";
import { filterKey, retryQuery, useQuery } from "../../lib/query";
import { buckets } from "../../lib/series";
import { Card, ErrorState, Skeleton } from "../../components/Card";
import { Kpi, Monogram } from "../../components/controls";
import { DataTable, type Column, type Sort } from "../../components/table";
import { AreaLine, HBars, Meter } from "../../components/charts";
import type { ScreenProps } from "../../app/App";
import { memoLast } from "../../lib/memoLast";

const PAGE = 25;
const HIGH_ERROR_RATE = 0.1;
const catColor = (i: number) => `var(--cat-${(i % 8) + 1})`;

export const periodLabel = (p: Period) => (p.kind === "custom" ? t("rango personalizado") : t(PERIODS.find((x) => x.kind === p.kind)!.label));

export function ToolsTable({ tools }: { tools: ToolStat[] }) {
  const rate = (r: ToolStat) => (r.calls ? r.errors / r.calls : 0);
  const maxCalls = Math.max(0, ...tools.map((r) => r.calls));
  // Columnas por datos: un array nuevo en cada pintado obligaría a la tabla a reordenar.
  const columns = useMemo((): Column<ToolStat>[] => [
    { key: "tool", label: t("Herramienta"), sortValue: (r) => r.tool, render: (r) => <span className="mono">{r.tool}</span> },
    {
      key: "calls",
      label: t("Llamadas"),
      sortValue: (r) => r.calls,
      render: (r) => (
        <span className="meter-cell">
          <span>{fmt.int(r.calls)}</span>
          <Meter value={r.calls} max={maxCalls} tone="neutral" height={5} />
        </span>
      ),
    },
    { key: "errors", label: t("Errores"), align: "right", sortValue: (r) => r.errors, render: (r) => fmt.int(r.errors) },
    { key: "rate", label: t("Tasa de error"), align: "right", sortValue: rate, render: (r) => <span className={rate(r) > HIGH_ERROR_RATE ? "text-error" : undefined}>{`${(rate(r) * 100).toFixed(1)}%`}</span> },
  ], [tools]);

  return <DataTable rows={tools} columns={columns} rowKey={(r) => r.tool} defaultSort={{ key: "calls", desc: true }} minWidth={520} />;
}

/** Columnas recordadas mientras no cambien sus argumentos ni el idioma. */
export const sessionColumns = memoLast(buildSessionColumns);

function buildSessionColumns(): Column<SessionRow>[] {
  const sortable = (v: (r: SessionRow) => number | string) => v;
  return [
    { key: "started", label: t("Inicio"), sortValue: sortable((r) => r.startedAt), render: (r) => fmt.dateTime(r.startedAt) },
    { key: "id", label: t("Sesión"), render: (r) => <span className="mono">{r.id.slice(0, 8)}</span> },
    {
      key: "agent",
      label: t("Agente"),
      sortValue: sortable((r) => r.agentName),
      render: (r) => (
        <span className="cell-icon">
          <Monogram agentId={r.agentId} name={r.agentName} />
          {r.agentName}
        </span>
      ),
    },
    { key: "branch", label: t("Rama"), sortValue: sortable((r) => r.branch ?? ""), render: (r) => r.branch ?? "—" },
    { key: "model", label: t("Modelo"), sortValue: sortable((r) => r.model ?? ""), render: (r) => (r.model ? <span title={r.model}>{modelName(r.model)}</span> : "—") },
    { key: "duration", label: t("Duración"), align: "right", sortValue: sortable((r) => r.endedAt - r.startedAt), render: (r) => fmt.duration(r.endedAt - r.startedAt) },
    { key: "turns", label: t("Turnos"), align: "right", sortValue: sortable((r) => r.turns), render: (r) => fmt.int(r.turns) },
    { key: "compactions", label: t("Compact."), align: "right", sortValue: sortable((r) => r.compactions), render: (r) => fmt.int(r.compactions) },
    { key: "cost", label: t("Coste"), align: "right", sortValue: sortable((r) => r.costUsd), render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
  ];
}

function Sessions({ projectKey, onOpen }: { projectKey: string; onOpen: (id: string) => void }) {
  const { filter } = useFilter();
  const [offset, setOffset] = useState(0);
  const [sort, setSort] = useState<Sort>({ key: "started", desc: true });
  const page = { limit: PAGE, offset, sort: sort.key as SessionSort, desc: sort.desc };
  const key = `${filterKey(filter)}|${projectKey}|${offset}|${sort.key}|${sort.desc}`;
  const snap = useQuery("list_sessions", key, () => api.sessions(filter, page, projectKey));
  return (
    <Card title={t("Sesiones")} snap={snap} retry={() => retryQuery("list_sessions", key)} isEmpty={(d) => d.total === 0} empty={{ title: t("Sin sesiones en este periodo"), text: t("Amplía el periodo para ver sesiones anteriores.") }}>
      {(d) => (
        <DataTable
          rows={d.rows}
          columns={sessionColumns()}
          rowKey={(r) => r.id}
          onRowClick={(r) => onOpen(r.id)}
          minWidth={900}
          server={{
            offset: d.offset,
            total: d.total,
            onPage: setOffset,
            sort,
            onSort: (s) => {
              setSort(s);
              setOffset(0);
            },
          }}
        />
      )}
    </Card>
  );
}

function Content({ d, period }: { d: Detail; period: Period }) {
  const p = d.project;
  const { filter } = useFilter();
  const starts = buckets(filter, "day", d.daily.map((x) => x.ts), Date.now());
  const byDay = new Map(d.daily.map((x) => [new Date(x.ts).setHours(0, 0, 0, 0), x.costUsd]));
  const values = starts.map((ts) => byDay.get(ts) ?? 0);
  const max = Math.max(0, ...values);
  const mean = values.length ? values.reduce((a, v) => a + v, 0) / values.length : 0;
  const share = (rows: { key: string; label: string; costUsd: number }[]) =>
    [...rows].sort((a, b) => b.costUsd - a.costUsd).map((r, i) => ({ key: r.key, label: r.label, value: r.costUsd, text: fmt.usd(r.costUsd), color: catColor(i) }));
  return (
    <>
      <header className="screen-head">
        <div className="screen-titles">
          <h1>{p.key ? p.name : t("(sin proyecto)")}</h1>
          {p.path && <span className="mono muted">{p.path}</span>}
          {p.branches.length > 0 && <span className="screen-question">{tn(p.branches.length, "{rama} · {n} rama", "{rama} · {n} ramas", { rama: p.branches[0] })}</span>}
        </div>
        <span className="monos">
          {p.agents.map((a) => (
            <Monogram key={a.id} agentId={a.id} name={a.name} size={28} />
          ))}
        </span>
      </header>
      <div className="kpis">
        <Kpi highlight label={t("Coste · {periodo}", { periodo: periodLabel(period) })} value={fmt.usd(p.costUsd)} />
        <Kpi label={t("Sesiones")} value={fmt.int(p.sessions)} />
        <Kpi label={t("Tiempo activo")} value={fmt.duration(p.activeMs)} />
        <Kpi label={t("Turnos")} value={fmt.int(p.turns)} />
        <Kpi label={t("Compactaciones")} value={fmt.int(p.compactions)} sub={tn(d.sessionsWithCompactions, "{n} sesión con compactación", "{n} sesiones con compactación")} />
        <Kpi label={t("Errores de herramientas")} value={fmt.int(p.toolErrors)} sub={tn(p.toolCalls, "de {n} llamada", "de {n} llamadas", { n: fmt.int(p.toolCalls) })} />
      </div>
      <Card title={t("Gasto diario")} subtitle={t("Máx. {x} · media {y}", { x: fmt.usd(max), y: fmt.usd(mean) })}>
        <AreaLine values={values} labels={starts.map(fmt.day)} ariaLabel={t("Gasto diario del proyecto")} format={fmt.usd} />
      </Card>
      <div className="row">
        <Card title={t("Reparto por actividad")}>
          <HBars ariaLabel={t("Reparto por actividad")} items={share(d.activities.map((a) => ({ key: a.key, label: t(activityLabel(a.key)), costUsd: a.costUsd })))} />
        </Card>
        <Card title={t("Coste por modelo")}>
          <HBars ariaLabel={t("Coste por modelo")} items={share(d.models.map((m) => ({ ...m, label: modelName(m.label) })))} />
        </Card>
        <Card title={t("Coste por rama")}>
          <HBars ariaLabel={t("Coste por rama")} items={share(d.branches)} />
        </Card>
      </div>
      <Card title={t("Herramientas más usadas")}>
        <ToolsTable tools={d.tools} />
      </Card>
    </>
  );
}

export function ProjectDetail({ projectKey, nav }: ScreenProps) {
  const { filter, period } = useFilter();
  const key = `${filterKey(filter)}|${projectKey}`;
  const snap = useQuery<Detail>("get_project_detail", key, () => api.projectDetail(projectKey ?? "", filter));
  return (
    <>
      {snap.error && !snap.data ? (
        <Card>
          <ErrorState message={snap.error} retry={() => retryQuery("get_project_detail", key)} />
        </Card>
      ) : !snap.data ? (
        <Skeleton height={420} />
      ) : (
        <Content d={snap.data} period={period} />
      )}
      <Sessions projectKey={projectKey ?? ""} onOpen={nav.openSession} />
    </>
  );
}
