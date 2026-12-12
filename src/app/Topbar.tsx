import { memo, useEffect, useReducer, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { agoParts, scheduleAgo } from "../lib/ago";
import { agentStyle } from "../lib/agents";
import type { AgentRow, ProjectRow } from "../lib/api";
import { filterStore, useFilterState, useLists } from "../lib/filterStore";
import { msg, t } from "../lib/i18n";
import { customRange, PERIODS, type Period } from "../lib/period";
import { queryStore } from "../lib/query";
import { Icon } from "./Sidebar";

const SHORT: Record<string, string> = { today: msg("Hoy"), "7d": msg("7 d"), "30d": msg("30 d"), "60d": msg("60 d"), "90d": msg("90 d"), all: msg("Todo") };
const MAX_DOTS = 5;

const AGO_TEXT = {
  s: (n: number) => t("hace {n} s", { n }),
  min: (n: number) => t("hace {n} min", { n }),
  h: (n: number) => t("hace {n} h", { n }),
};

/** «Actualizado hace 12 s»: se vuelve a pintar solo cuando cambia el texto y con la ventana visible. */
const Updated = memo(function Updated({ ts }: { ts: number }) {
  const [, rerender] = useReducer((x: number) => x + 1, 0);
  useEffect(() => scheduleAgo(document, ts, rerender), [ts]);
  const { unit, n } = agoParts(Date.now() - ts);
  return <>{t("Actualizado {ago}", { ago: AGO_TEXT[unit](n) })}</>;
});

/** Menú desplegable anclado a su botón; se cierra con Escape o al pulsar fuera. */
function Menu({ label, className, perf, children }: { label: ReactNode; className: string; perf?: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);
  return (
    <div
      className={`menu ${className}`}
      ref={root}
      onKeyDown={(e) => {
        if (e.key === "Escape") setOpen(false);
      }}
    >
      <button type="button" className="btn btn-secondary topbar-btn" aria-expanded={open} data-perf={perf} onClick={() => setOpen((o) => !o)}>
        {label}
        <Icon d="M6 9l6 6 6-6" size={14} />
      </button>
      {open && <div className="popover menu-pop">{children}</div>}
    </div>
  );
}

function CheckList<K extends string | number>({ items, hidden, onToggle, onAll, perf }: { items: { key: K; label: string; color?: string }[]; hidden: ReadonlySet<K>; onToggle: (k: K) => void; onAll: () => void; perf?: string }) {
  return (
    <>
      <div className="menu-list">
        {items.map((x) => (
          <label key={x.key} className="menu-check">
            <input type="checkbox" aria-label={x.label} data-perf={perf && `${perf}-${x.key}`} checked={!hidden.has(x.key)} onChange={() => onToggle(x.key)} />
            {x.color && <span className="dot" style={{ background: x.color }} />}
            <span className="ellipsis">{x.label}</span>
          </label>
        ))}
      </div>
      <button type="button" className="btn btn-ghost btn-sm menu-all" onClick={onAll}>
        {t("Seleccionar todos")}
      </button>
    </>
  );
}

function CustomRange({ active, onApply }: { active: boolean; onApply: (p: Period) => void }) {
  const [open, setOpen] = useState(false);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const range = customRange(from, to);
  return (
    <div className="menu" onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
      <button type="button" className={`segment ${active ? "segment-on" : ""}`} aria-label={t("Rango personalizado")} title={t("Rango personalizado")} aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <Icon d="M4 6h16v14H4zM4 10h16M9 3v4M15 3v4" size={14} />
      </button>
      {open && (
        <div className="popover range-pop">
          <label className="field">
            <span>{t("Desde")}</span>
            <input className="input" type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
          </label>
          <label className="field">
            <span>{t("Hasta")}</span>
            <input className="input" type="date" value={to} onChange={(e) => setTo(e.target.value)} />
          </label>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={!range}
            onClick={() => {
              if (!range) return;
              onApply(range);
              setOpen(false);
            }}
          >
            {t("Aplicar rango")}
          </button>
        </div>
      )}
    </div>
  );
}

const summary = (hidden: number, total: number, all: string, some: string) => (hidden === 0 ? t(all) : t(some, { n: Math.max(0, total - hidden) }));

export function TopbarView(p: {
  period: Period;
  onPeriod: (p: Period) => void;
  agents: AgentRow[];
  hiddenAgents: ReadonlySet<string>;
  onToggleAgent: (id: string) => void;
  onAllAgents: () => void;
  projects: ProjectRow[];
  hiddenProjects: ReadonlySet<number>;
  onToggleProject: (id: number) => void;
  onAllProjects: () => void;
  pending: boolean;
  lastUpdate: number | null;
  onSearch: () => void;
  onSettings: () => void;
}) {
  const [query, setQuery] = useState("");
  const hiddenA = p.agents.filter((a) => p.hiddenAgents.has(a.id)).length;
  const hiddenP = p.projects.filter((x) => p.hiddenProjects.has(x.id)).length;
  const visibleAgents = p.agents.filter((a) => !p.hiddenAgents.has(a.id));
  const q = query.trim().toLowerCase();
  const shownProjects = q ? p.projects.filter((x) => x.name.toLowerCase().includes(q)) : p.projects;
  const isMac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);
  return (
    <header className="topbar">
      <div className="segmented" role="radiogroup" aria-label={t("Periodo")}>
        {PERIODS.map((d) => {
          const on = p.period.kind === d.kind;
          return (
            <button key={d.kind} type="button" role="radio" aria-checked={on} data-perf={`period-${d.kind}`} className={`segment ${on ? "segment-on" : ""}`} title={t(d.label)} aria-label={t(d.label)} onClick={() => p.onPeriod({ kind: d.kind })}>
              {t(SHORT[d.kind])}
            </button>
          );
        })}
        <CustomRange active={p.period.kind === "custom"} onApply={p.onPeriod} />
      </div>
      <Menu
        className="filter-agents"
        perf="agents"
        label={
          <>
            <span className="dots" aria-hidden>
              {visibleAgents.slice(0, MAX_DOTS).map((a) => (
                <span key={a.id} className="dot" style={{ background: agentStyle(a.id).color }} />
              ))}
            </span>
            {summary(hiddenA, p.agents.length, msg("Todos los agentes"), msg("{n} agentes"))}
          </>
        }
      >
        <CheckList items={p.agents.map((a) => ({ key: a.id, label: a.name, color: agentStyle(a.id).color }))} hidden={p.hiddenAgents} onToggle={p.onToggleAgent} onAll={p.onAllAgents} perf="agent" />
      </Menu>
      <Menu className="filter-projects" label={summary(hiddenP, p.projects.length, msg("Todos los proyectos"), msg("{n} proyectos"))}>
        <input type="search" className="input menu-search" aria-label={t("Buscar proyecto")} placeholder={t("Buscar proyecto")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <CheckList items={shownProjects.map((x) => ({ key: x.id, label: x.name }))} hidden={p.hiddenProjects} onToggle={p.onToggleProject} onAll={p.onAllProjects} />
      </Menu>
      <button type="button" className="btn btn-secondary topbar-btn search-btn" onClick={p.onSearch}>
        <Icon d="M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4" size={14} />
        <span>{t("Buscar…")}</span>
        <kbd>{isMac ? "⌘K" : "Ctrl K"}</kbd>
      </button>
      <span className="status" aria-live="polite">
        <span className={`dot ${p.pending ? "dot-accent pulse" : "dot-idle"}`} />
        {p.pending ? t("Actualizando…") : p.lastUpdate !== null ? <Updated ts={p.lastUpdate} /> : null}
      </span>
      <button type="button" className="btn btn-ghost icon-btn" aria-label={t("Ajustes")} title={t("Ajustes")} onClick={p.onSettings}>
        <Icon d="M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
      </button>
    </header>
  );
}

const subscribePending = (l: () => void) => queryStore.onPending(l);

/** Barra superior conectada al filtro global y a la caché de consultas. */
export const Topbar = memo(function Topbar({ lastUpdate, onSearch, onSettings }: { lastUpdate: number | null; onSearch: () => void; onSettings: () => void }) {
  const { agents, projects } = useLists();
  const s = useFilterState((x) => x);
  const pending = useSyncExternalStore(subscribePending, () => queryStore.pending() > 0);
  return (
    <TopbarView
      period={s.period}
      onPeriod={filterStore.setPeriod}
      agents={agents}
      hiddenAgents={s.hiddenAgents}
      onToggleAgent={filterStore.toggleAgent}
      onAllAgents={filterStore.showAllAgents}
      projects={projects}
      hiddenProjects={s.hiddenProjects}
      onToggleProject={filterStore.toggleProject}
      onAllProjects={() => filterStore.onlyProject(null, [])}
      pending={pending}
      lastUpdate={lastUpdate}
      onSearch={onSearch}
      onSettings={onSettings}
    />
  );
});
