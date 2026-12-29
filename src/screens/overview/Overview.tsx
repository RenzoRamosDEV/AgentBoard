import { invoke } from "@tauri-apps/api/core";
import { Fragment, useEffect, useMemo, useReducer, useRef, useState, type ReactNode } from "react";
import { api, type AgentRow, type BreakdownRow, type Filter, type Summary, type TodayLiveData } from "../../lib/api";
import { agentStyle, byStackOrder } from "../../lib/agents";
import { budgetStatus } from "../../lib/budget";
import { signedDelta } from "../../lib/delta";
import { filterStore } from "../../lib/filterStore";
import { fmt } from "../../lib/format";
import { markdownSummary } from "../../lib/markdownSummary";
import { msg, t } from "../../lib/i18n";
import { monthStart, PERIODS, type Period } from "../../lib/period";
import { filterKey, retryQuery, useQuery } from "../../lib/query";
import { buckets, stackSeries, type Bucket } from "../../lib/series";
import { todayRanges } from "../../lib/today";
import { loadDashboard, type DashboardPart } from "../../lib/useData";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Kpi, Monogram } from "../../components/controls";
import { HBars, ProgressBar, Sparkline, StackedArea } from "../../components/charts";
import type { Nav, ScreenProps } from "../../app/App";
import { GithubPanel } from "./GithubPanel";
import { Partial, partialNote, periodText, ScreenHeader, useDashboard, useScopeText } from "../common";

/** Los apartados del Resumen que lee esta pantalla. */
const SECTIONS = ["summary", "agents", "hourly", "dailyByAgent", "month", "projects", "prev"] as const;
type Data = DashboardPart<(typeof SECTIONS)[number]>;

const COPY_FEEDBACK_MS = 2_000;
const LIVE_TICK_MS = 30_000;
/** Consulta de «Hoy en vivo»; se renombra al cambiar la forma del dato, para no leer el anterior de la caché. */
const LIVE_QUERY = "today_live_scoped";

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
      <Kpi large highlight label={t("Gasto total")} value={fmt.usd(d.costUsd)} partial={partialNote(d.unpricedModels)} sub={<SpendVsPrevious cur={d.costUsd} prev={prev} period={period} />} />
      <Kpi large label={t("Ritmo de gasto")} value={<>{fmt.usd(d.burnRateUsdH)}{unit(" /h")}</>} sub={t("{n} h activas", { n: activeHours.toFixed(1) })} />
      <Kpi large label={t("Sesiones")} value={fmt.int(d.sessions)} sub={t("{x} de media por sesión", { x: fmt.usd(perSession) })} />
      <Kpi label={t("Llamadas al modelo")} value={fmt.int(d.calls)} sub={t("{x} de media por llamada", { x: fmt.usd3(perCall) })} />
      <Kpi label={t("Tokens")} value={<>{fmt.tokens(d.inputTokens)}{unit(` ${t("entrada")}`)}</>} sub={<span>{tNodes(msg("{x} de salida"), { x: <span className="kpi-sub-strong">{fmt.tokens(d.outputTokens)}</span> })}</span>} />
      <Kpi label={t("Acierto de caché")} value={fmt.pct(d.cacheHit)} sub={<span>{tNodes(msg("Ahorro gracias a la caché: {x}"), { x: <span className="kpi-sub-accent">{fmt.usd(d.cacheSavingsUsd)}</span> })}</span>} />
    </div>
  );
}

/** Con Hoy, gasto por hora de los agentes visibles. */
function useHourlyByAgent(filter: Filter, agents: AgentRow[], enabled: boolean) {
  const ids = agents.filter((a) => !filter.agents || filter.agents.includes(a.id)).map((a) => a.id);
  const scope = { ...filter, agents: ids };
  return useQuery("hourly_by_agent", enabled ? filterKey(scope) : "-", async () =>
    enabled && ids.length ? api.hourlyByAgent(scope) : [],
  );
}

function SpendOverTime({ data, filter, today, agents }: { data: Data; filter: Filter; today: boolean; agents: AgentRow[] }) {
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
      <StackedArea bars={bars} height={220} format={fmt.usd} axisFormat={fmt.usdAxis} ariaLabel={t(today ? "Gasto en el tiempo por hora y agente" : "Gasto en el tiempo por día y agente")} />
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

interface Live extends Omit<TodayLiveData, "hourly"> {
  hourly: number[];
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
  const scope: Filter = { agents: filter.agents, projects: filter.projects };
  const today = todayRanges(Date.now()).today;
  const scopeKey = `${filterKey(scope)}|${today}`;
  // Clave estable (sin la marca del tick): cada tick vuelve a pedir la misma entrada en vez de
  // crear otra, que llenaría la caché y expulsaría lo cargado por otras pantallas.
  const key = scopeKey;
  const current = useRef({ key, today });
  current.current = { key, today };
  const [, rerender] = useReducer((x: number) => x + 1, 0);
  useEffect(() => {
    if (!visible) return;
    const id = setInterval(() => {
      // Al cambiar de día se repinta para usar la clave del día nuevo; si no, se repite la petición.
      if (todayRanges(Date.now()).today !== current.current.today) rerender();
      else void retryQuery(LIVE_QUERY, current.current.key);
    }, LIVE_TICK_MS);
    return () => clearInterval(id);
  }, [visible]);
  const q = useQuery<Live | null>(LIVE_QUERY, visible ? key : "hidden", async () => {
    if (!visible) return null;
    const at = Date.now();
    const data = await api.todayLive(scope, at);
    const byHour = new Map(data.hourly.map((p) => [p.ts, p.costUsd]));
    const hourly = buckets({ from: todayRanges(at).today }, "hour", [], at).map((ts) => byHour.get(ts) ?? 0);
    return { ...data, hourly };
  });
  const shown = useRef<{ scope: string; data: Live } | null>(null);
  if (q.data) shown.current = { scope: scopeKey, data: q.data };
  const live = shown.current?.scope === scopeKey ? shown.current.data : null;
  const s = live?.session;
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

function Budget({ data, limit, nav }: { data: Data; limit: number | null; nav: Nav }) {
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

function AgentsShare({ rows }: { rows: BreakdownRow[] }) {
  return (
    <HBars
      ariaLabel={t("Reparto por agente")}
      items={rows
        .filter((r) => r.costUsd > 0)
        .sort((a, b) => b.costUsd - a.costUsd)
        .map((r) => ({ key: r.key, label: r.label, value: r.costUsd, text: fmt.usd(r.costUsd), color: agentStyle(r.key).color, lead: <Monogram agentId={r.key} name={r.label} /> }))}
    />
  );
}

/**
 * «Copiar resumen»: Markdown del filtro con el que se cargó lo que se ve (no el que haya ahora),
 * con los modelos pedidos al pulsar para no cargarlos en cada visita al Resumen.
 */
function CopySummary({ d, period }: { d: Data; period: Period }) {
  const scope = useScopeText();
  const [state, setState] = useState<"idle" | "busy" | "copied" | "error">("idle");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = async () => {
    setState("busy");
    const text = (async () => {
      const { models } = await loadDashboard(invoke, d.filter, null, monthStart().getTime(), ["models"]);
      const days = PERIODS.find((p) => p.kind === period.kind)?.days;
      return markdownSummary({ period: periodText(period), scope, summary: d.summary, prev: d.prev?.summary ?? null, days, projects: d.projects, models });
    })();
    let next: typeof state = "copied";
    try {
      await writeToClipboard(text);
    } catch {
      next = "error";
    }
    setState(next);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setState("idle"), COPY_FEEDBACK_MS);
  };
  const feedback = state === "copied" ? t("Resumen copiado") : state === "error" ? t("No se pudo copiar el resumen") : "";
  return (
    <>
      <button type="button" className="btn btn-sm" disabled={state === "busy"} onClick={() => void copy()}>
        {feedback || t("Copiar resumen")}
      </button>
      <span role="status" className="sr-only">{feedback}</span>
    </>
  );
}

/**
 * WebKit (macOS, Linux) solo deja escribir en el portapapeles durante el clic: con `ClipboardItem`
 * se escribe ya y el texto llega cuando esté listo; sin él, se espera al texto.
 */
async function writeToClipboard(text: Promise<string>) {
  if (typeof ClipboardItem === "undefined") return navigator.clipboard.writeText(await text);
  const blob = text.then((s) => new Blob([s], { type: "text/plain" }));
  return navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
}

export function Overview({ nav, settings }: ScreenProps) {
  const dash = useDashboard(SECTIONS);
  const { snap, retry, filter, period, agents } = dash;
  const d = snap.data;
  const today = period.kind === "today";
  const idleToday = today && d?.summary.calls === 0;
  return (
    <div className="overview-main">
      <ScreenHeader id="overview" actions={d && !idleToday ? <CopySummary d={d} period={period} /> : undefined} />
      <GithubPanel openSettings={nav.openSettings} />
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
      {d && (
        <Card title={t("Reparto por agente")}>
          <AgentsShare rows={d.agents} />
        </Card>
      )}
    </div>
  );
}
