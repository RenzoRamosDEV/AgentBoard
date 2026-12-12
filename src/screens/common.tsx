/** Piezas comunes de las pantallas: cabecera, datos del Resumen y aviso de cifras parciales. */
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api, type BreakdownRow, type PriceRow } from "../lib/api";
import { useFilter, useFilterState } from "../lib/filterStore";
import { fmt, modelName } from "../lib/format";
import { topAndRest } from "../lib/chart";
import { Donut } from "../components/charts/index";
import { t } from "../lib/i18n";
import { screenInfo, type ScreenId } from "../lib/nav";
import { monthStart, periodRange, type Period } from "../lib/period";
import { filterKey, retryQuery, useQuery } from "../lib/query";
import { dashboardKey, loadDashboard } from "../lib/useData";
import { PartialNotice, partialInfo } from "../components/notices";
import type { Nav } from "../app/App";

const DAY_MS = 864e5;
const TOP_MODELS = 4;
const catColor = (i: number) => `var(--cat-${(i % 8) + 1})`;

/** «6 dic 2026 – 12 dic 2026», «12 dic 2026» o «Todo el historial». */
export function periodText(p: Period, now = new Date()): string {
  const r = periodRange(p, now);
  if (r.from === undefined) return t("Todo el historial");
  const last = (r.to ?? now.getTime()) - (r.to === undefined ? 0 : DAY_MS);
  const a = fmt.date(r.from);
  const b = fmt.date(last);
  return a === b ? a : `${a} – ${b}`;
}

export function scopeText(hiddenAgents: number, agents: number, hiddenProjects: number, projects: number): string {
  const a = hiddenAgents ? t("{n} agentes", { n: Math.max(0, agents - hiddenAgents) }) : t("Todos los agentes");
  const p = hiddenProjects ? t("{n} proyectos", { n: Math.max(0, projects - hiddenProjects) }) : t("Todos los proyectos");
  return `${a} · ${p}`;
}

/** Título, pregunta y, a la derecha, el rango del periodo y el ámbito del filtro (o `meta`). */
export function ScreenHeader({ id, meta, actions }: { id: ScreenId; meta?: ReactNode; actions?: ReactNode }) {
  const info = screenInfo(id);
  const { agents, projects, period } = useFilter();
  const hiddenAgents = useFilterState((s) => s.hiddenAgents);
  const hiddenProjects = useFilterState((s) => s.hiddenProjects);
  const ha = agents.filter((a) => hiddenAgents.has(a.id)).length;
  const hp = projects.filter((p) => hiddenProjects.has(p.id)).length;
  return (
    <header className="screen-head">
      <div className="screen-titles">
        <h1>{t(info.title)}</h1>
        <p className="screen-question">{t(info.question)}</p>
      </div>
      <div className="screen-side">
        {actions}
        <div className="screen-meta">
          {meta ?? (
            <>
              <div>{periodText(period)}</div>
              <div>{scopeText(ha, agents.length, hp, projects.length)}</div>
            </>
          )}
        </div>
      </div>
    </header>
  );
}

/** Resumen completo del filtro activo (una petición, compartida por las pantallas de coste). */
export function useDashboard() {
  const f = useFilter();
  const monthFrom = monthStart().getTime();
  const key = dashboardKey(f.filter, f.singleProject, f.prevFilter, monthFrom);
  const snap = useQuery("get_dashboard_snapshot", key, () => loadDashboard(invoke, f.filter, f.singleProject, f.prevFilter, monthFrom));
  return { snap, retry: () => retryQuery("get_dashboard_snapshot", key), ...f };
}

/** Precios del filtro (para contar las llamadas sin precio). */
export function usePrices() {
  const { filter } = useFilter();
  const key = filterKey(filter);
  const snap = useQuery<PriceRow[]>("list_prices", key, () => api.prices(filter));
  return { snap, retry: () => retryQuery("list_prices", key) };
}

/** Aviso de cifras parciales si hay modelos sin precio en el filtro. */
export function Partial({ unpriced, nav }: { unpriced: string[] | undefined; nav: Nav }) {
  const prices = usePrices();
  const info = partialInfo(unpriced ?? [], prices.snap.data);
  return info ? <PartialNotice calls={info.calls} models={info.models} onReview={() => nav.go("pricing")} /> : null;
}

/** Explicación del asterisco del gasto total con modelos sin precio. */
export const partialAsterisk = (unpriced: string[] | undefined) => (unpriced?.length ? t("No incluye las llamadas de modelos sin precio conocido") : undefined);

/** Donut de los 4 modelos de más gasto y el resto, con su leyenda. */
export function ModelsShare({ rows, center }: { rows: BreakdownRow[]; center?: (total: number) => string }) {
  const items = topAndRest(
    rows.map((r) => ({ key: r.key, label: modelName(r.label), value: r.costUsd })),
    TOP_MODELS,
    t("Resto"),
  ).map((x, i) => ({ ...x, color: x.key === "__rest" ? "var(--chart-neutral)" : catColor(i) }));
  const total = rows.reduce((a, r) => a + r.costUsd, 0);
  return (
    <div className="share">
      <Donut ariaLabel={t("Reparto por modelo")} items={items} center={center ? center(total) : fmt.usd(total)} centerSub={t("{n} modelos", { n: rows.length })} />
      <div className="legend legend-col">
        {items.map((x) => (
          <span key={x.key} className="legend-item">
            <span className="legend-swatch" style={{ background: x.color }} />
            <span className="ellipsis">{x.label}</span>
            <span className="mono">{fmt.usd(x.value)}</span>
          </span>
        ))}
      </div>
    </div>
  );
}

