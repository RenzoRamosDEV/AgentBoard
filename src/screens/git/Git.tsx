import { useEffect, useMemo, useRef } from "react";
import { api, type BranchStatus, type GitBranchRow, type GitCommitRow, type GitOverview } from "../../lib/api";
import { filterStore, useFilter } from "../../lib/filterStore";
import { fmt } from "../../lib/format";
import { msg, t, tn } from "../../lib/i18n";
import { filterKey, retryQuery, useQuery } from "../../lib/query";
import { lastGitKey, loadLastGit, saveLastGit } from "../../lib/lastGit";
import { buckets } from "../../lib/series";
import { Card, EmptyState, ErrorState, Skeleton } from "../../components/Card";
import { Chip, Kpi, type Tone } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import { DualAxis } from "../../components/charts";
import { GithubMark } from "../../components/GithubMark";
import { useGithubAccount } from "../../lib/githubAccount";
import type { ScreenProps } from "../../app/App";
import { periodText, ScreenHeader } from "../common";

const STATUS: Record<BranchStatus, { label: string; tone: Tone }> = {
  active: { label: msg("Activa"), tone: "info" },
  merged: { label: msg("Fusionada"), tone: "success" },
  abandoned: { label: msg("Abandonada"), tone: "neutral" },
};

/** Pasadas extra y espera entre ellas para completar los repos que el plazo dejó sin leer. */
const MAX_PASSES = 20;
const PASS_DELAY_MS = 1500;

const usdOrDash = (x: number | null) => (x === null ? "—" : fmt.usd(x));

const branchColumns = (): Column<GitBranchRow>[] => [
  { key: "project", label: t("Proyecto"), sortValue: (r) => r.project, render: (r) => r.project },
  { key: "branch", label: t("Rama"), sortValue: (r) => r.branch, render: (r) => <span className="mono">{r.branch}</span> },
  { key: "commits", label: t("Commits"), align: "right", sortValue: (r) => r.commits, render: (r) => fmt.int(r.commits) },
  { key: "cost", label: t("Coste en IA"), align: "right", sortValue: (r) => r.costUsd, render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
  { key: "sessions", label: t("Sesiones"), align: "right", sortValue: (r) => r.sessions, render: (r) => fmt.int(r.sessions) },
  { key: "last", label: t("Última actividad"), align: "right", sortValue: (r) => r.lastTs, render: (r) => fmt.day(r.lastTs) },
  { key: "status", label: t("Estado"), sortValue: (r) => r.status, render: (r) => <Chip tone={STATUS[r.status].tone}>{t(STATUS[r.status].label)}</Chip> },
];

const commitColumns = (now: number): Column<GitCommitRow>[] => [
  { key: "hash", label: t("Commit"), render: (r) => <span className="mono">{r.shortHash}</span> },
  {
    key: "subject",
    label: t("Mensaje"),
    render: (r) => (
      <span className="ellipsis commit-subject" title={r.subject}>
        {r.subject}
      </span>
    ),
  },
  { key: "branch", label: t("Rama"), render: (r) => <span className="mono">{r.branch ?? "—"}</span> },
  { key: "project", label: t("Proyecto"), render: (r) => r.project },
  { key: "date", label: t("Fecha"), align: "right", render: (r) => fmt.commitDate(r.ts, now) },
  { key: "cost", label: t("Coste en IA"), align: "right", render: (r) => (r.costUsd === null ? <span className="faint">{t("sin sesiones")}</span> : <span className="cost">{fmt.usd(r.costUsd)}</span>) },
];

function Content({ g, range }: { g: GitOverview; range: { from?: number; to?: number } }) {
  const starts = buckets(range, "day", g.daily.map((d) => d.ts), Date.now());
  const byDay = new Map(g.daily.map((d) => [new Date(d.ts).setHours(0, 0, 0, 0), d]));
  const days = starts.map((ts) => byDay.get(ts) ?? { ts, commits: 0, costUsd: 0 });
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
          labels={days.map((d) => fmt.day(d.ts))}
          bars={days.map((d) => d.commits)}
          line={days.map((d) => d.costUsd)}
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
      <Card title={t("Ramas")}>
        <DataTable rows={g.branches} columns={branchColumns()} rowKey={(r) => `${r.projectKey}|${r.branch}`} defaultSort={{ key: "last", desc: true }} minWidth={900} />
      </Card>
      <Card title={t("Últimos commits")}>
        <DataTable rows={g.commitsLatest} columns={commitColumns(Date.now())} rowKey={(r) => r.hash} minWidth={900} />
      </Card>
    </>
  );
}

function GitData() {
  const { filter, period } = useFilter();
  const key = filterKey(filter);
  const snap = useQuery<GitOverview>("get_git_overview", key, () => api.gitOverview(filter));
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
  const passes = useRef({ key, n: 0 });
  if (passes.current.key !== key) passes.current = { key, n: 0 };
  useEffect(() => {
    if (!fresh?.unread?.length) {
      passes.current.n = 0;
      return;
    }
    if (passes.current.n >= MAX_PASSES) return;
    const id = setTimeout(() => {
      passes.current.n += 1;
      retryQuery("get_git_overview", key);
    }, PASS_DELAY_MS);
    return () => clearTimeout(id);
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
  return <GitData />;
}
