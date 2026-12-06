import { memo, useEffect, useReducer, useState } from "react";
import { agoParts, scheduleAgo } from "../lib/ago";
import { filterStore, useFilterState, useLists } from "../lib/filterStore";
import type { AgentRow, ProjectRow } from "../lib/api";
import { fmt } from "../lib/format";
import { t } from "../lib/i18n";
import { PERIODS, previousRange, type Period } from "../lib/period";
import { Popover } from "./Popover";
import { DownloadIcon, SearchIcon } from "./Icons";

interface Props {
  period: Period;
  setPeriod: (p: Period) => void;
  agents: AgentRow[];
  projects: ProjectRow[];
  hiddenAgents: ReadonlySet<string>;
  hiddenProjects: ReadonlySet<number>;
  toggleAgent: (id: string) => void;
  toggleProject: (id: number) => void;
  onlyProject: (id: number | null) => void;
  /** Hora (epoch ms) de la última relectura de los logs. */
  lastScan: number | null;
  /** `true` justo después de una relectura en vivo. */
  flash: boolean;
  onExport: (format: "csv" | "json") => void;
  compare: boolean;
  setCompare: (v: boolean) => void;
  /** `false` con «Todo», que no tiene periodo anterior. */
  canCompare: boolean;
  onSearch: () => void;
}

const AGO_TEXT = {
  s: (n: number) => t("hace {n} s", { n }),
  min: (n: number) => t("hace {n} min", { n }),
  h: (n: number) => t("hace {n} h", { n }),
};

/** «En vivo · hace 12 s»: se vuelve a pintar solo cuando cambia el texto, nunca con la ventana oculta. */
export const Ago = memo(function Ago({ ts }: { ts: number }) {
  const [, rerender] = useReducer((x: number) => x + 1, 0);
  useEffect(() => scheduleAgo(document, ts, rerender), [ts]);
  const { unit, n } = agoParts(Date.now() - ts);
  return <>{t("En vivo · {ago}", { ago: AGO_TEXT[unit](n) })}</>;
});

/** Barra superior conectada al filtro global: solo se vuelve a pintar con lo que muestra. */
export const Topbar = memo(function Topbar(p: { lastScan: number | null; flash: boolean; onSearch: () => void; onExport: (format: "csv" | "json") => void }) {
  const { agents, projects } = useLists();
  const s = useFilterState((x) => x);
  return (
    <TopbarView
      period={s.period}
      setPeriod={filterStore.setPeriod}
      agents={agents}
      projects={projects}
      hiddenAgents={s.hiddenAgents}
      hiddenProjects={s.hiddenProjects}
      toggleAgent={filterStore.toggleAgent}
      toggleProject={filterStore.toggleProject}
      onlyProject={(id) => filterStore.onlyProject(id, projects.map((x) => x.id))}
      lastScan={p.lastScan}
      flash={p.flash}
      compare={s.compare}
      setCompare={filterStore.setCompare}
      canCompare={previousRange(s.period) != null}
      onSearch={p.onSearch}
      onExport={p.onExport}
    />
  );
});

/** Barra superior: periodo, agentes, proyectos, estado en vivo y exportar. */
function TopbarView(p: Props) {
  const [projectQ, setProjectQ] = useState("");
  const shownAgents = p.agents.filter((a) => !p.hiddenAgents.has(a.id)).length;
  const shownProjects = p.projects.filter((x) => !p.hiddenProjects.has(x.id));
  const projectsLabel =
    p.hiddenProjects.size === 0
      ? t("Todos")
      : shownProjects.length === 1
        ? shownProjects[0].name
        : t("{n} de {m}", { n: shownProjects.length, m: p.projects.length });
  const projects = p.projects.filter((x) => x.name.toLowerCase().includes(projectQ.trim().toLowerCase()));

  return (
    <div className="topbar">
      <div className="segmented" role="group" aria-label={t("Periodo")}>
        {PERIODS.map((x) => (
          <button key={x.kind} type="button" data-perf={`period-${x.kind}`} className={`segment ${p.period.kind === x.kind ? "active" : ""}`} aria-pressed={p.period.kind === x.kind} onClick={() => p.setPeriod({ kind: x.kind })}>
            {t(x.label)}
          </button>
        ))}
      </div>

      <Popover
        ariaLabel={t("Agentes")}
        perf="agents"
        label={
          <>
            <span className="muted">{t("Agentes")}</span>
            <b>{p.hiddenAgents.size === 0 ? t("Todos") : t("{n} de {m}", { n: shownAgents, m: p.agents.length })}</b>
          </>
        }
      >
        {p.agents.length === 0 && <p className="muted small">{t("Todavía no se ha detectado ningún agente.")}</p>}
        <ul className="checklist">
          {p.agents.map((a) => (
            <li key={a.id}>
              <label title={a.logRoot}>
                <input type="checkbox" data-perf={`agent-${a.id}`} checked={!p.hiddenAgents.has(a.id)} onChange={() => p.toggleAgent(a.id)} />
                <span className="name">{a.name}</span>
                <span className="muted num">{fmt.usd(a.costUsd)}</span>
              </label>
            </li>
          ))}
        </ul>
      </Popover>

      <Popover
        ariaLabel={t("Proyectos")}
        label={
          <>
            <span className="muted">{t("Proyectos")}</span>
            <b className="ellipsis">{projectsLabel}</b>
          </>
        }
      >
        <div className="popover-head">
          <label className="search">
            <SearchIcon />
            <input type="search" placeholder={t("Buscar proyecto…")} value={projectQ} onChange={(e) => setProjectQ(e.target.value)} aria-label={t("Buscar proyecto")} />
          </label>
          {p.hiddenProjects.size > 0 && (
            <button className="link" onClick={() => p.onlyProject(null)}>
              {t("Todos")}
            </button>
          )}
        </div>
        <ul className="checklist scroll">
          {projects.map((x) => (
            <li key={x.id}>
              <label title={x.cwd}>
                <input type="checkbox" checked={!p.hiddenProjects.has(x.id)} onChange={() => p.toggleProject(x.id)} />
                <span className="name">{x.name}</span>
                <span className="muted num">{fmt.usd(x.costUsd)}</span>
              </label>
              <button className="link only" onClick={() => p.onlyProject(x.id)} title={t("Ver solo este proyecto")}>
                {t("solo")}
              </button>
            </li>
          ))}
          {!projects.length && <li className="muted small">{t("Sin proyectos")}</li>}
        </ul>
      </Popover>

      <button
        type="button"
        className="chip-button"
        role="switch"
        aria-checked={p.compare && p.canCompare}
        disabled={!p.canCompare}
        title={p.canCompare ? undefined : t("«Todo» no tiene periodo anterior")}
        onClick={() => p.setCompare(!p.compare)}
      >
        <span className={`switch ${p.compare && p.canCompare ? "on" : ""}`} aria-hidden />
        <span className="long-label">{t("Comparar con periodo anterior")}</span>
        <span className="short-label">{t("Comparar")}</span>
      </button>

      <div className="topbar-spacer" />

      <div className={`live ${p.flash ? "flash" : ""}`} role="status" aria-live="polite">
        <span className="live-dot" />
        <span>{p.lastScan == null ? t("En vivo") : <Ago ts={p.lastScan} />}</span>
      </div>

      <button type="button" className="chip-button search-button" onClick={p.onSearch} aria-label={t("Buscar")} aria-keyshortcuts="Control+K">
        <SearchIcon />
        <span className="long-label">{t("Buscar…")}</span>
        <kbd className="long-label">Ctrl K</kbd>
      </button>

      <Popover ariaLabel={t("Exportar")} align="right" chevron={false} className="icon-only" label={<DownloadIcon />}>
        {(close) => (
          <div className="menu">
            <p className="muted small">{t("Descarga los datos del periodo y los filtros actuales.")}</p>
            <button className="menu-item" onClick={() => (p.onExport("csv"), close())}>
              CSV
            </button>
            <button className="menu-item" onClick={() => (p.onExport("json"), close())}>
              JSON
            </button>
          </div>
        )}
      </Popover>
    </div>
  );
}
