import { useEffect, useMemo, useReducer, useRef } from "react";
import { api, type GitOverview } from "../../lib/api";
import { filterStore, useFilter } from "../../lib/filterStore";
import { fmt } from "../../lib/format";
import { t, tn } from "../../lib/i18n";
import { filterKey, queryStore, retryQuery, useQuery } from "../../lib/query";
import { lastGitKey, loadLastGit, saveLastGit } from "../../lib/lastGit";
import { buckets } from "../../lib/series";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Kpi } from "../../components/controls";
import { DualAxis } from "../../components/charts";
import { GithubMark } from "../../components/GithubMark";
import { useGithubAccount } from "../../lib/githubAccount";
import type { Nav, ScreenProps } from "../../app/App";
import { periodText, ScreenHeader } from "../common";
import { PullRequests } from "./PullRequests";

/** Pasadas extra y espera entre ellas para completar los repos que el plazo dejó sin leer. */
const MAX_PASSES = 20;
const PASS_DELAY_MS = 1500;

/** Intervalo mínimo entre dos lecturas de los repos provocadas por avisos de datos. */
const GIT_OVERVIEW_QUERY = { live: false, staleMs: 60_000 } as const;

const usdOrDash = (x: number | null) => (x === null ? "—" : fmt.usd(x));

function Content({ g, range }: { g: GitOverview; range: { from?: number; to?: number } }) {
  // Días, etiquetas y series del gráfico solo se rehacen al cambiar los datos o el periodo.
  const { labels, bars, line } = useMemo(() => {
    const starts = buckets(range, "day", g.daily.map((d) => d.ts), Date.now());
    const byDay = new Map(g.daily.map((d) => [new Date(d.ts).setHours(0, 0, 0, 0), d]));
    const days = starts.map((ts) => byDay.get(ts) ?? { ts, commits: 0, costUsd: 0 });
    return { labels: days.map((d) => fmt.day(d.ts)), bars: days.map((d) => d.commits), line: days.map((d) => d.costUsd) };
  }, [g.daily, range.from, range.to]);
  return (
    <>
      <div className="kpis">
        <Kpi label={t("Commits del periodo")} value={fmt.int(g.commits)} sub={t("{x} al día", { x: g.commitsPerDay.toFixed(1) })} />
        <Kpi label={t("Ramas activas")} value={fmt.int(g.activeBranches)} sub={t("{a} fusionadas · {b} abandonadas", { a: g.mergedBranches, b: g.abandonedBranches })} />
        <Kpi highlight label={t("Coste medio por commit")} value={usdOrDash(g.costPerCommitUsd)} />
      </div>
      <Card title={t("Commits por día y gasto en IA")}>
        <DualAxis
          ariaLabel={t("Commits por día y gasto en IA")}
          labels={labels}
          bars={bars}
          line={line}
          barLabel={t("Commits")}
          lineLabel={t("Gasto en IA")}
          lineFormat={fmt.usdAxis}
        />
        <div className="legend">
          <span className="legend-item">
            <span className="legend-swatch" style={{ background: "var(--chart-neutral)" }} />
            {t("Commits")}
          </span>
          <span className="legend-item">
            <span className="legend-swatch" style={{ background: "var(--accent)" }} />
            {t("Gasto en IA")}
          </span>
        </div>
      </Card>
    </>
  );
}

function GitData({ nav }: { nav: Nav }) {
  const { filter, period } = useFilter();
  const key = filterKey(filter);
  // Leer los repos es caro y no depende de cada aviso de datos: se refresca como mucho una vez
  // por minuto (con el primer aviso tras caducar), además de «Reintentar» y las pasadas.
  const snap = useQuery<GitOverview>("get_git_overview", key, () => api.gitOverview(filter), GIT_OVERVIEW_QUERY);
  // Al abrir la app la caché de consultas está vacía y leer los repos tarda: mientras llega la
  // respuesta se pinta el último resumen recibido para esta misma petición.
  const shape = lastGitKey(period, filter);
  const stored = useMemo(() => loadLastGit(shape), [shape]);
  const fresh = snap.data;
  useEffect(() => {
    if (fresh) saveLastGit(shape, fresh);
  }, [fresh, shape]);
  // Con el plazo corto de la pantalla, los repos grandes llegan en pasadas: mientras queden
  // repos sin leer se vuelve a pedir (lo ya leído está en caché) hasta un máximo de pasadas.
  // Una respuesta igual a la anterior no cambia `fresh` (la caché conserva la referencia), así
  // que la siguiente pasada se encadena al terminar la petición y no a un cambio de los datos.
  const passes = useRef({ key, n: 0 });
  if (passes.current.key !== key) passes.current = { key, n: 0 };
  const [, rerender] = useReducer((x: number) => x + 1, 0);
  useEffect(() => {
    if (!fresh?.unread?.length) {
      passes.current.n = 0;
      return;
    }
    let cancelled = false;
    let id: ReturnType<typeof setTimeout> | undefined;
    const next = () => {
      if (cancelled) return;
      // Sin más pasadas: se repinta para pasar de «Leyendo…» a «Resultados parciales».
      if (passes.current.n >= MAX_PASSES) return rerender();
      id = setTimeout(() => {
        passes.current.n += 1;
        // Si la pasada falla se deja de reintentar (el aviso pasa a «Resultados parciales»).
        void retryQuery("get_git_overview", key).then(() => {
          if (!queryStore.snapshot(`get_git_overview|${key}`).error) next();
        });
      }, PASS_DELAY_MS);
    };
    if (passes.current.n < MAX_PASSES) next();
    return () => {
      cancelled = true;
      clearTimeout(id);
    };
  }, [fresh, key]);
  const g = fresh ?? (snap.error ? undefined : (stored ?? undefined));
  const updating = !fresh && g !== undefined;
  // Mientras queden pasadas, los repos sin leer se están leyendo: no es un resultado parcial.
  const unread = g?.unread?.length ?? 0;
  const reading = unread > 0 && !snap.error && passes.current.n < MAX_PASSES;
  const canWiden = period.kind !== "90d" && period.kind !== "all";
  return (
    <>
      <ScreenHeader
        id="git"
        meta={
          <>
            <div>{`${periodText(period)}${g ? ` · ${tn(g.repos, "{n} repositorio local", "{n} repositorios locales", { n: fmt.int(g.repos) })}` : ""}`}</div>
            {updating && <div className="faint">{t("Actualizando…")}</div>}
            {g && g.skipped.length > 0 && (
              <div className="warn-text" title={g.skipped.map((s) => `${s.project}: ${s.reason}`).join("\n")}>
                {tn(g.skipped.length, "{n} repositorio no se pudo leer", "{n} repositorios no se pudieron leer", { n: fmt.int(g.skipped.length) })}
              </div>
            )}
            {reading && (
              <div className="faint" title={g?.unread?.join("\n")}>
                {tn(unread, "Leyendo {n} repositorio más…", "Leyendo {n} repositorios más…", { n: fmt.int(unread) })}
              </div>
            )}
            {unread > 0 && !reading && (
              <div className="warn-text" title={g?.unread?.join("\n")}>
                {tn(unread, "Resultados parciales: {n} repositorio sin leer por falta de tiempo", "Resultados parciales: {n} repositorios sin leer por falta de tiempo", { n: fmt.int(unread) })}
              </div>
            )}
          </>
        }
      />
      {snap.error && !g ? (
        <Card>
          <ErrorState message={snap.error} retry={() => retryQuery("get_git_overview", key)} />
        </Card>
      ) : !g ? (
        <Skeleton height={420} />
      ) : !g.gitAvailable ? (
        <Card>
          <EmptyState title={t("No se encontró git en este equipo")} text={t("Instala git y vuelve a abrir AgentBoard para relacionar el gasto con tus commits.")} />
        </Card>
      ) : g.repos === 0 ? (
        <Card>
          <EmptyState
            title={t("Ningún proyecto con repositorio git en este periodo")}
            text={t("Los proyectos de tus sesiones no están en un repositorio git, o no hubo sesiones en ellos en este periodo.")}
            action={canWiden ? { label: t("Ampliar a 90 días"), onClick: () => filterStore.setPeriod({ kind: "90d" }) } : undefined}
          />
        </Card>
      ) : (
        <Content g={g} range={filter} />
      )}
      <PullRequests nav={nav} />
    </>
  );
}

export function Git({ nav }: ScreenProps) {
  const account = useGithubAccount();
  if (account.data === undefined && !account.error)
    return (
      <>
        <ScreenHeader id="git" />
        <Skeleton height={420} />
      </>
    );
  if (!account.data)
    return (
      <>
        <ScreenHeader id="git" />
        <Card>
          <EmptyState
            icon={<GithubMark />}
            title={t("Conecta tu cuenta de GitHub")}
            text={t("La sección Git cuenta los commits hechos con los emails de tu cuenta de GitHub. Conéctala en Ajustes.")}
            action={{ label: t("Ir a Ajustes"), onClick: () => nav.openSettings("github") }}
          />
        </Card>
      </>
    );
  return <GitData nav={nav} />;
}
