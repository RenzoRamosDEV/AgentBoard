import { useMemo, useState } from "react";
import { api, type ProjectSummary } from "../../lib/api";
import { useFilter } from "../../lib/filterStore";
import { fmt, modelName } from "../../lib/format";
import { t } from "../../lib/i18n";
import { normalize } from "../../lib/palette";
import { filterKey, retryQuery, useQuery } from "../../lib/query";
import { Card, EmptyState } from "../../components/Card";
import { Menu, Monogram } from "../../components/controls";
import { DataTable, type Column } from "../../components/table";
import type { ScreenProps } from "../../app/App";
import { ScreenHeader } from "../common";
import { MergeProjectsButton, ProjectMerges } from "./MergeProjects";

const projectName = (r: ProjectSummary) => (r.key ? r.name : t("(sin proyecto)"));

const matches = (r: ProjectSummary, q: string) => [projectName(r), r.path ?? "", ...r.branches].some((v) => normalize(v).includes(q));

const COLUMNS_KEY = "agentboard.projects.columns";
const COLUMN_ORDER = ["name", "cost", "agents", "sessions", "active", "model", "branches", "turns", "compactions", "tools", "subagents", "last"];
const DEFAULT_COLUMNS = COLUMN_ORDER.slice(0, 6);

const storage = () => {
  try {
    return localStorage;
  } catch {
    return null;
  }
};

function loadColumns(): string[] {
  try {
    const saved: unknown = JSON.parse(storage()?.getItem(COLUMNS_KEY) ?? "null");
    const known = Array.isArray(saved) ? COLUMN_ORDER.filter((k) => saved.includes(k)) : [];
    return known.length ? known : DEFAULT_COLUMNS;
  } catch {
    return DEFAULT_COLUMNS;
  }
}

function saveColumns(keys: string[]) {
  try {
    storage()?.setItem(COLUMNS_KEY, JSON.stringify(keys));
  } catch {
    // Sin almacenamiento la elección dura lo que la sesión.
  }
}

function columns(now: number): Column<ProjectSummary>[] {
  return [
    {
      key: "name",
      label: t("Proyecto"),
      sortValue: (r) => projectName(r).toLowerCase(),
      render: (r) => <span title={r.path ?? undefined}>{projectName(r)}</span>,
    },
    { key: "cost", label: t("Coste"), align: "right", sortValue: (r) => r.costUsd, render: (r) => <span className="cost">{fmt.usd(r.costUsd)}</span> },
    {
      key: "agents",
      label: t("Agentes"),
      sortValue: (r) => r.agents.length,
      render: (r) => (
        <span className="monos">
          {r.agents.map((a) => (
            <Monogram key={a.id} agentId={a.id} name={a.name} />
          ))}
        </span>
      ),
    },
    { key: "sessions", label: t("Sesiones"), align: "right", sortValue: (r) => r.sessions, render: (r) => fmt.int(r.sessions) },
    { key: "active", label: t("Tiempo activo"), align: "right", sortValue: (r) => r.activeMs, render: (r) => fmt.duration(r.activeMs) },
    { key: "model", label: t("Modelo principal"), sortValue: (r) => r.model ?? "", render: (r) => (r.model ? <span title={r.model}>{modelName(r.model)}</span> : "—") },
    { key: "branches", label: t("Ramas"), align: "right", sortValue: (r) => r.branches.length, render: (r) => (r.branches.length ? fmt.int(r.branches.length) : "—") },
    { key: "turns", label: t("Turnos"), align: "right", sortValue: (r) => r.turns, render: (r) => fmt.int(r.turns) },
    { key: "compactions", label: t("Compact."), align: "right", sortValue: (r) => r.compactions, render: (r) => fmt.int(r.compactions) },
    {
      key: "tools",
      label: t("Herramientas · errores"),
      align: "right",
      sortValue: (r) => r.toolCalls,
      render: (r) => (
        <>
          {fmt.int(r.toolCalls)} · <span className={r.toolErrors ? "text-error" : undefined}>{fmt.int(r.toolErrors)}</span>
        </>
      ),
    },
    { key: "subagents", label: t("Subagentes"), align: "right", sortValue: (r) => r.subagentCalls, render: (r) => fmt.int(r.subagentCalls) },
    { key: "last", label: t("Último uso"), align: "right", sortValue: (r) => r.lastTs, render: (r) => fmt.commitDate(r.lastTs, now) },
  ];
}

function ColumnsMenu({ columns, visible, onToggle }: { columns: Column<ProjectSummary>[]; visible: string[]; onToggle: (key: string) => void }) {
  return (
    <Menu className="columns-menu" label={t("Columnas")}>
      <div className="menu-list">
        {columns
          .filter((c) => c.key !== "name")
          .map((c) => (
            <label key={c.key} className="menu-check">
              <input type="checkbox" aria-label={String(c.label)} checked={visible.includes(c.key)} onChange={() => onToggle(c.key)} />
              <span className="ellipsis">{c.label}</span>
            </label>
          ))}
      </div>
    </Menu>
  );
}

export function Projects({ nav }: ScreenProps) {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const snap = useQuery<ProjectSummary[]>("list_project_summaries", key, () => api.projectSummaries(filter));
  const [query, setQuery] = useState("");
  const q = normalize(query);
  const rows = useMemo(() => (snap.data ?? []).filter((r) => !q || matches(r, q)), [snap.data, q]);
  const sum = (f: (r: ProjectSummary) => number) => rows.reduce((a, r) => a + f(r), 0);
  const [visible, setVisible] = useState(loadColumns);
  // «Ahora» de las fechas relativas, fijado por respuesta: las columnas no cambian en cada pintado.
  const all = useMemo(() => columns(Date.now()), [snap.data]);
  const shown = useMemo(() => all.filter((c) => c.key === "name" || visible.includes(c.key)), [all, visible]);
  const toggle = (key: string) => {
    const next = COLUMN_ORDER.filter((k) => (k === key ? !visible.includes(k) : visible.includes(k)));
    setVisible(next);
    saveColumns(next);
  };
  return (
    <>
      <ScreenHeader id="projects" />
      <Card
        snap={snap}
        retry={() => retryQuery("list_project_summaries", key)}
        isEmpty={(d) => d.length === 0}
        empty={{ title: t("Sin proyectos en este periodo"), text: t("Cuando uses un agente en un proyecto aparecerá aquí.") }}
        title={t("Proyectos")}
        actions={
          <>
            <input type="search" className="input" aria-label={t("Buscar proyecto")} placeholder={t("Buscar proyecto")} value={query} onChange={(e) => setQuery(e.target.value)} />
            <ColumnsMenu columns={all} visible={visible} onToggle={toggle} />
            <MergeProjectsButton />
          </>
        }
      >
        {() =>
          rows.length === 0 ? (
            <EmptyState title={t("Ningún proyecto coincide con «{q}».", { q: query })} text={t("Prueba con otro nombre, ruta o rama.")} />
          ) : (
            <DataTable
              rows={rows}
              columns={shown}
              rowKey={(r) => r.key}
              defaultSort={{ key: "cost", desc: true }}
              onRowClick={(r) => nav.openProject(r.key, r.name)}
              totals={{
                name: t("Total"),
                sessions: fmt.int(sum((r) => r.sessions)),
                active: fmt.duration(sum((r) => r.activeMs)),
                turns: fmt.int(sum((r) => r.turns)),
                compactions: fmt.int(sum((r) => r.compactions)),
                tools: `${fmt.int(sum((r) => r.toolCalls))} · ${fmt.int(sum((r) => r.toolErrors))}`,
                subagents: fmt.int(sum((r) => r.subagentCalls)),
                cost: fmt.usd(sum((r) => r.costUsd)),
              }}
            />
          )
        }
      </Card>
      <ProjectMerges />
      <p className="note">{t("Haz clic en el nombre de un proyecto para ver su detalle. Las cabeceras con flechas ordenan la tabla.")}</p>
    </>
  );
}
