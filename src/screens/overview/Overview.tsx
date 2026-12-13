import { Fragment, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, type AgentRow, type BreakdownRow, type Filter, type Finding, type ProjectSummary, type SessionRow, type SeriesPoint, type Severity, type Summary } from "../../lib/api";
import { agentStyle, byStackOrder } from "../../lib/agents";
import { budgetStatus } from "../../lib/budget";
import { signedDelta } from "../../lib/delta";
import { filterStore, useFilter } from "../../lib/filterStore";
import { fmt } from "../../lib/format";
import { msg, t } from "../../lib/i18n";
import { insightAction, insightText, severityLabel } from "../../lib/insights";
import { screenInfo } from "../../lib/nav";
import { PERIODS, type Period } from "../../lib/period";
import { filterKey, retryQuery, useQuery } from "../../lib/query";
import { buckets, stackSeries, type Bucket } from "../../lib/series";
import { lastUsedSession, todayRanges } from "../../lib/today";
import type { DashboardData } from "../../lib/useData";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Kpi, Monogram } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { HBars, ProgressBar, Sparkline, StackedBars } from "../../components/charts";
import type { Nav, ScreenProps } from "../../app/App";
import { GithubPanel } from "./GithubPanel";
import { ModelsShare, Partial, partialAsterisk, ScreenHeader, useDashboard } from "../common";

const LIVE_TICK_MS = 30_000;
/** Consulta de «Hoy en vivo»; se renombra al cambiar la forma del dato, para no leer el anterior de la caché. */
const LIVE_QUERY = "today_live_minute";
const TOP_PROJECTS = 5;

/** `t(key)` con cada `{var}` sustituido por un nodo (p. ej. un importe con su color). */
function tNodes(key: string, nodes: Record<string, ReactNode>): ReactNode[] {
  const marks = Object.fromEntries(Object.keys(nodes).map((k) => [k, `\u0000${k}\u0000`]));
  return t(key, marks)
    .split("\u0000")
    .map((part, i) => (i % 2 ? <Fragment key={i}>{nodes[part]}</Fragment> : part));
}

const ARROW_UP = "M7 14l5-5 5 5";
const ARROW_DOWN = "M7 10l5 5 5-5";

/** Variación del gasto frente al periodo anterior del mismo largo, o el aviso de que no lo hay. */
function SpendVsPrevious({ cur, prev, period }: { cur: number; prev: Summary | null; period: Period }) {
  const days = PERIODS.find((p) => p.kind === period.kind)?.days;
  const delta = prev && days ? signedDelta(cur, prev.costUsd, false) : null;
  if (!delta || !days) return <>{t("sin periodo anterior")}</>;
  return (
    <>
      <span className={`delta delta-${delta.tone}`}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d={delta.up ? ARROW_UP : ARROW_DOWN} />
        </svg>
        {delta.text}
      </span>
      <span>{days === 1 ? t("vs ayer") : t("vs {n} días anteriores", { n: days })}</span>
    </>
  );
}

const unit = (text: string) => <span className="kpi-unit">{text}</span>;

function Kpis({ d, prev, period }: { d: Summary; prev: Summary | null; period: Period }) {
  const perSession = d.sessions ? d.costUsd / d.sessions : 0;
  const perCall = d.calls ? d.costUsd / d.calls : 0;
  const activeHours = d.burnRateUsdH > 0 ? d.costUsd / d.burnRateUsdH : 0;
  return (
    <div className="kpis kpis-3">
      <Kpi large highlight label={t("Gasto total")} value={fmt.usd(d.costUsd)} asterisk={partialAsterisk(d.unpricedModels)} sub={<SpendVsPrevious cur={d.costUsd} prev={prev} period={period} />} />
      <Kpi large label={t("Ritmo de gasto")} value={<>{fmt.usd(d.burnRateUsdH)}{unit(" /h")}</>} sub={t("{n} h activas", { n: activeHours.toFixed(1) })} />
      <Kpi large label={t("Sesiones")} value={fmt.int(d.sessions)} sub={t("{x} de media por sesión", { x: fmt.usd(perSession) })} />
      <Kpi label={t("Llamadas al modelo")} value={fmt.int(d.calls)} sub={t("{x} de media por llamada", { x: fmt.usd3(perCall) })} />
      <Kpi label={t("Tokens")} value={<>{fmt.tokens(d.inputTokens)}{unit(` ${t("entrada")}`)}</>} sub={tNodes(msg("{x} de salida"), { x: <span className="kpi-sub-strong">{fmt.tokens(d.outputTokens)}</span> })} />
      <Kpi label={t("Acierto de caché")} value={fmt.pct(d.cacheHit)} sub={tNodes(msg("Ahorro gracias a la caché: {x}"), { x: <span className="kpi-sub-accent">{fmt.usd(d.cacheSavingsUsd)}</span> })} />
    </div>
  );
}

/** Con Hoy, gasto por hora de cada agente visible (una consulta por agente, en paralelo). */
function useHourlyByAgent(filter: Filter, agents: AgentRow[], enabled: boolean) {
  const visible = filter.agents ? agents.filter((a) => filter.agents!.includes(a.id)) : agents;
  const key = `${filterKey(filter)}|${visible.map((a) => a.id).join(",")}`;
  return useQuery<SeriesPoint[]>("hourly_by_agent", enabled ? key : "-", async () => {
    if (!enabled) return [];
    const series = await Promise.all(visible.map((a) => api.timeseries({ ...filter, agents: [a.id] }, "hour").then((pts) => pts.map((p) => ({ ts: p.ts, key: a.id, label: a.name, costUsd: p.costUsd, calls: p.calls, outputTokens: p.outputTokens })))));
    return series.flat();
  });
}

function SpendOverTime({ data, filter, today, agents }: { data: DashboardData; filter: Filter; today: boolean; agents: AgentRow[] }) {
  const hourly = useHourlyByAgent(filter, agents, today);
  const bucket: Bucket = today ? "hour" : "day";
  const points = today ? (hourly.data ?? []) : data.dailyByAgent;
  const bars = useMemo(() => {
    const starts = buckets(filter, bucket, points.map((p) => p.ts), Date.now());
    return stackSeries(points, starts, bucket, {
      order: byStackOrder,
      color: (k) => agentStyle(k).color,
      label: (ts) => (bucket === "hour" ? fmt.time(ts) : fmt.day(ts)),
    });
  }, [points, filter, bucket]);
  const legend = bars[0]?.segments ?? [];
  return (
    <>
      <StackedBars bars={bars} height={220} format={fmt.usd} axisFormat={fmt.usdAxis} ariaLabel={t(today ? "Gasto en el tiempo por hora y agente" : "Gasto en el tiempo por día y agente")} />
      <div className="legend">
        {legend.map((s) => (
          <span key={s.key} className="legend-item">
            <span className="legend-swatch" style={{ background: s.color }} />
            {s.label}
          </span>
        ))}
      </div>
    </>
  );
}

interface Live {
  at: number;
  today: number;
  lastMinute: number;
  lastHour: number;
  hourly: number[];
  last: { session: SessionRow; active: boolean } | null;
}

/** Visibilidad de la ventana: oculta no se piden datos en vivo. */
function useVisible() {
  const [visible, setVisible] = useState(() => document.visibilityState !== "hidden");
  useEffect(() => {
    const on = () => setVisible(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  return visible;
}

function TodayLive({ filter, nav }: { filter: Filter; nav: Nav }) {
  const visible = useVisible();
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (!visible) return;
    const id = setInterval(() => setTick((n) => n + 1), LIVE_TICK_MS);
    return () => clearInterval(id);
  }, [visible]);
  const scope: Filter = { agents: filter.agents, projects: filter.projects };
  const key = `${filterKey(scope)}|${tick}`;
  const q = useQuery<Live | null>(LIVE_QUERY, visible ? key : "hidden", async () => {
    if (!visible) return null;
    const at = Date.now();
    const r = todayRanges(at);
    const [today, lastMinute, lastHour, sessions, hourly] = await Promise.all([
      api.summary({ ...scope, from: r.today }),
      api.summary({ ...scope, from: at - 60_000 }),
      api.summary({ ...scope, from: at - 3_600_000 }),
      api.sessions({ ...scope, from: r.today }, { limit: 200 }),
      api.timeseries({ ...scope, from: r.today }, "hour"),
    ]);
    const byHour = new Map(hourly.map((p) => [p.ts, p.costUsd]));
    const hours = buckets({ from: r.today }, "hour", [], at).map((ts) => byHour.get(ts) ?? 0);
    return { at, today: today.costUsd, lastMinute: lastMinute.costUsd, lastHour: lastHour.costUsd, hourly: hours, last: lastUsedSession(sessions.rows, at) };
  });
  const shown = useRef<Live | null>(null);
  if (q.data) shown.current = q.data;
  const live = shown.current;
  const s = live?.last?.active ? live.last.session : null;
  return (
    <Card
      title={t("Hoy en vivo")}
      subtitle={t("Se actualiza mientras trabajas")}
      actions={
        <span className="live-badge">
          <span className="dot dot-accent pulse" />
          {t("En directo")}
        </span>
      }
    >
      {q.error && !live ? (
        <ErrorState message={q.error} retry={() => retryQuery(LIVE_QUERY, key)} />
      ) : !live ? (
        <Skeleton height={90} />
      ) : (
        <div className="live">
          <div className="live-figure">
            <div className="live-numbers">
              <span className="live-value">{fmt.usd(live.today)}</span>
              <span className="live-rate">{t("+{m} en el último minuto · {h}/h ahora", { m: fmt.usd(live.lastMinute), h: fmt.usd(live.lastHour) })}</span>
            </div>
            <Sparkline className="live-spark" values={live.hourly} color="var(--accent)" areaFill="var(--accent-area)" width={220} height={56} label={t("Gasto por hora hoy")} />
          </div>
          {s && (
            <div className="live-session">
              <div className="live-session-head">
                <span>{t("Sesión activa")}</span>
                <button type="button" className="link link-quiet" onClick={() => nav.openSession(s.id)}>
                  {t("Ver sesión")}
                </button>
              </div>
              <div className="live-session-row">
                <Monogram agentId={s.agentId} name={s.agentName} size={28} />
                <div className="live-session-text">
                  <span className="mono ellipsis">
                    {s.project ?? t("(sin proyecto)")}
                    {s.branch && <span className="muted"> · {s.branch}</span>}
                  </span>
                  <span className="mono muted ellipsis">{[s.agentName, s.model].filter(Boolean).join(" · ")}</span>
                </div>
                <div className="live-session-cost">
                  <span className="live-session-usd">{fmt.usd(s.costUsd)}</span>
                  <span className="muted">{fmt.duration(s.endedAt - s.startedAt)}</span>
                </div>
              </div>
            </div>
          )}
        </div>
      )}
    </Card>
  );
}

function Budget({ data, limit, nav }: { data: DashboardData; limit: number | null; nav: Nav }) {
  const month = new Date().toLocaleDateString(undefined, { month: "long" });
  const spent = data.month.reduce((a, p) => a + p.costUsd, 0);
  if (!limit)
    return (
      <Card title={t("Presupuesto de {mes}", { mes: month })}>
        <EmptyState title={t("Sin presupuesto mensual")} text={t("Define un límite para ver el gasto del mes frente a él.")} action={{ label: t("Definir presupuesto"), onClick: () => nav.openSettings("presupuesto") }} />
      </Card>
    );
  const b = budgetStatus(spent, limit);
  return (
    <Card
      className={b.over ? "card-danger" : undefined}
      title={t("Presupuesto de {mes}", { mes: month })}
      subtitle={t("Mensual · {limite}", { limite: fmt.usd(limit) })}
      actions={
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => nav.openSettings("presupuesto")}>
          {t("Ajustar")}
        </button>
      }
    >
      <div className="budget">
        <div className="kpi-row">
          <span className={`live-value ${b.over ? "text-error" : ""}`}>{fmt.usd(spent)}</span>
          <span className="muted">{fmt.pct(b.pct)}</span>
        </div>
        <ProgressBar value={spent} max={limit} label={t("Presupuesto")} tone={b.over ? "error" : b.near ? "warning" : "accent"} />
        <p className={b.over ? "note text-error" : "note"}>
          {b.over
            ? t("Has superado el presupuesto en {exceso} · proyección {proyeccion}", { exceso: fmt.usd(b.exceed), proyeccion: fmt.usd(b.projected) })
            : t("Proyección a fin de mes: {proyeccion}", { proyeccion: fmt.usd(b.projected) })}
        </p>
      </div>
    </Card>
  );
}

function TopProjects({ nav }: { nav: Nav }) {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const snap = useQuery<ProjectSummary[]>("list_project_summaries", key, () => api.projectSummaries(filter));
  const columns: Column<ProjectSummary & { share: number }>[] = [
    {
      key: "name",
      label: t("Proyecto"),
      render: (r) => (
        <span className="cell-two">
          <span>{r.key ? r.name : t("(sin proyecto)")}</span>
          {r.branches[0] && <small>{r.branches[0]}</small>}
        </span>
      ),
    },
    {
      key: "agents",
      label: t("Agentes"),
      render: (r) => (
        <span className="monos">
          {r.agents.map((a) => (
            <Monogram key={a.id} agentId={a.id} name={a.name} />
          ))}
        </span>
      ),
    },
    { key: "share", label: t("Proporción"), render: (r) => <ProgressBar value={r.share} max={1} label={r.name} /> },
    { key: "sessions", label: t("Sesiones"), align: "right", render: (r) => fmt.int(r.sessions) },
    { key: "cost", label: t("Coste"), align: "right", render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
  ];
  return (
    <Card
      title={t("Top proyectos")}
      snap={snap}
      retry={() => retryQuery("list_project_summaries", key)}
      isEmpty={(d) => d.length === 0}
      empty={{ title: t("Sin proyectos en este periodo"), text: t("Cuando uses un agente en un proyecto aparecerá aquí.") }}
      actions={
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => nav.go("projects")}>
          {t("Ver todos los proyectos")}
        </button>
      }
    >
      {(d) => {
        const total = d.reduce((a, p) => a + p.costUsd, 0);
        const rows = [...d]
          .sort((a, b) => b.costUsd - a.costUsd)
          .slice(0, TOP_PROJECTS)
          .map((p) => ({ ...p, share: total > 0 ? p.costUsd / total : 0 }));
        return <DataTable rows={rows} columns={columns} rowKey={(r) => r.key} paginate={false} onRowClick={(r) => nav.openProject(r.key, r.name)} minWidth={560} />;
      }}
    </Card>
  );
}

function AgentsShare({ rows }: { rows: BreakdownRow[] }) {
  return (
    <HBars
      ariaLabel={t("Reparto por agente")}
      items={[...rows]
        .sort((a, b) => b.costUsd - a.costUsd)
        .map((r) => ({ key: r.key, label: r.label, value: r.costUsd, text: fmt.usd(r.costUsd), color: agentStyle(r.key).color, lead: <Monogram agentId={r.key} name={r.label} /> }))}
    />
  );
}

const SEVERITY_ORDER: Severity[] = ["critical", "warn", "info", "good"];
const SEVERITY_ICON: Record<Severity, string> = {
  critical: "M12 3 2 21h20zM12 10v5M12 18h.01",
  warn: "M12 8v5M12 16h.01M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
  info: "M12 11v6M12 7h.01M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
  good: "M5 12l5 5L20 7",
};

function Insights({ nav }: { nav: Nav }) {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const snap = useQuery<Finding[]>("get_insights", key, () => api.insights(filter));
  return (
    <Card
      title={t("Insights")}
      subtitle={t("Recomendaciones a partir de tu uso")}
      snap={snap}
      retry={() => retryQuery("get_insights", key)}
      isEmpty={(d) => d.length === 0}
      empty={{ title: t("Sin recomendaciones en este periodo"), text: t("Cuando algo merezca tu atención aparecerá aquí.") }}
    >
      {(d) => (
        <div className="insights">
          {[...d]
            .sort((a, b) => SEVERITY_ORDER.indexOf(a.severity) - SEVERITY_ORDER.indexOf(b.severity))
            .map((f, i) => {
              const { title, text } = insightText(f);
              const action = insightAction(f.kind);
              return (
                <article key={i} className={`insight insight-${f.severity}`}>
                  <span className="insight-icon" aria-hidden>
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7">
                      <path d={SEVERITY_ICON[f.severity]} />
                    </svg>
                  </span>
                  <div className="insight-body">
                    <span className="insight-severity">{severityLabel(f.severity)}</span>
                    <h3 className="insight-title">{title}</h3>
                    {text && <p className="insight-text">{text}</p>}
                    {action && (
                      <button type="button" className="btn btn-sm" onClick={() => nav.go(action)}>
                        {t("Ver {pantalla}", { pantalla: t(screenInfo(action).title) })}
                      </button>
                    )}
                  </div>
                </article>
              );
            })}
        </div>
      )}
    </Card>
  );
}

export function Overview({ nav, settings }: ScreenProps) {
  const dash = useDashboard();
  const { snap, retry, filter, period, agents } = dash;
  const d = snap.data;
  const today = period.kind === "today";
  const idleToday = today && d?.summary.calls === 0;
  return (
    <div className="overview-layout">
      <GithubPanel user={settings?.githubUser ?? null} openSettings={nav.openSettings} />
      <div className="overview-main">
        <ScreenHeader id="overview" />
        <Partial unpriced={d?.summary.unpricedModels} nav={nav} />
        {snap.error && !d ? (
          <Card>
            <ErrorState message={snap.error} retry={retry} />
          </Card>
        ) : !d ? (
          <div className="kpis kpis-3" aria-busy="true">
            {Array.from({ length: 6 }, (_, i) => (
              <Skeleton key={i} height={96} />
            ))}
          </div>
        ) : idleToday ? (
          <Card>
            <EmptyState title={t("Todavía no hay actividad hoy")} text={t("Cuando uses un agente hoy, sus cifras aparecerán aquí.")} action={{ label: t("Ver los últimos 7 días"), onClick: () => filterStore.setPeriod({ kind: "7d" }) }} />
          </Card>
        ) : (
          <Kpis d={d.summary} prev={d.prev?.summary ?? null} period={period} />
        )}
        {d && !idleToday && (
          <Card title={t("Gasto en el tiempo")}>
            <SpendOverTime data={d} filter={filter} today={today} agents={agents} />
          </Card>
        )}
        <div className="row">
          <TodayLive filter={filter} nav={nav} />
          {d ? <Budget data={d} limit={settings?.monthlyBudget ?? null} nav={nav} /> : <Skeleton height={150} />}
        </div>
        <TopProjects nav={nav} />
        {d && (
          <div className="row">
            <Card title={t("Reparto por agente")}>
              <AgentsShare rows={d.agents} />
            </Card>
            <Card title={t("Reparto por modelo")} subtitle={t("Top 4 y resto")}>
              <ModelsShare rows={d.models} />
            </Card>
          </div>
        )}
        <Insights nav={nav} />
      </div>
    </div>
  );
}
