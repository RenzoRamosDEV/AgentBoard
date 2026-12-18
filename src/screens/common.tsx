/** Piezas comunes de las pantallas: cabecera, datos del Resumen y aviso de cifras parciales. */
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { api, type BreakdownRow, type PriceRow } from "../lib/api";
import { useFilter, useFilterState } from "../lib/filterStore";
import { fmt, modelName } from "../lib/format";
import { topAndRest } from "../lib/chart";
import { ShareBar } from "../components/charts";
import { t, tn } from "../lib/i18n";
import { screenInfo, type ScreenId } from "../lib/nav";
import { monthStart, periodRange, type Period } from "../lib/period";
import { filterKey, retryQuery, useQuery } from "../lib/query";
import { dashboardKey, loadDashboard, type DashboardSection } from "../lib/useData";
import { PartialNotice, partialInfo } from "../components/notices";
import type { Nav } from "../app/App";

const TOP_MODELS = 6;
const catColor = (i: number) => `var(--cat-${(i % 8) + 1})`;

/** «6 dic 2026 – 12 dic 2026», «12 dic 2026» o «Todo el historial». */
export function periodText(p: Period, now = new Date()): string {
  const r = periodRange(p, now);
  if (r.from === undefined) return t("Todo el historial");
  const last = r.to === undefined ? now.getTime() : r.to - 1;
  const a = fmt.date(r.from);
  const b = fmt.date(last);
  return a === b ? a : `${a} – ${b}`;
}

export function scopeText(hiddenAgents: number, agents: number, hiddenProjects: number, projects: number): string {
  const a = hiddenAgents ? tn(Math.max(0, agents - hiddenAgents), "{n} agente", "{n} agentes") : t("Todos los agentes");
  const p = hiddenProjects ? tn(Math.max(0, projects - hiddenProjects), "{n} proyecto", "{n} proyectos") : t("Todos los proyectos");
  return `${a} · ${p}`;
}

/** Texto del ámbito del filtro activo («Todos los agentes · 2 proyectos»). */
export function useScopeText(): string {
  const { agents, projects } = useFilter();
  const hiddenAgents = useFilterState((s) => s.hiddenAgents);
  const hiddenProjects = useFilterState((s) => s.hiddenProjects);
  const ha = agents.filter((a) => hiddenAgents.has(a.id)).length;
  const hp = projects.filter((p) => hiddenProjects.has(p.id)).length;
  return scopeText(ha, agents.length, hp, projects.length);
}

/** Título, pregunta y, a la derecha, el rango del periodo y el ámbito del filtro (o `meta`). */
export function ScreenHeader({ id, meta, actions }: { id: ScreenId; meta?: ReactNode; actions?: ReactNode }) {
  const info = screenInfo(id);
  const { period } = useFilter();
  const scope = useScopeText();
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
              <div>{scope}</div>
            </>
          )}
        </div>
      </div>
    </header>
  );
}

/** Los apartados del Resumen que lee una pantalla de coste, para el filtro activo (una petición). */
export function useDashboard<S extends DashboardSection>(sections: readonly S[]) {
  const f = useFilter();
  const monthFrom = monthStart().getTime();
  const key = dashboardKey(f.filter, f.prevFilter, monthFrom, sections);
  const snap = useQuery("get_dashboard_snapshot", key, () => loadDashboard(invoke, f.filter, f.prevFilter, monthFrom, sections));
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

/** Explicación de la etiqueta «parcial» del gasto total con modelos sin precio. */
export const partialNote = (unpriced: string[] | undefined) => (unpriced?.length ? t("No incluye las llamadas de modelos sin precio conocido") : undefined);

/** Barra apilada de los 6 modelos de más gasto y el resto, con su lista. */
export function ModelsShare({ rows, footer }: { rows: BreakdownRow[]; footer: (total: number) => string }) {
  const rest = `${t("Resto")} (${rows.length - TOP_MODELS})`;
  const items = topAndRest(
    rows.map((r) => ({ key: r.key, label: modelName(r.label), value: r.costUsd })),
    TOP_MODELS,
    rest,
  ).map((x, i) => ({ ...x, color: x.key === "__rest" ? "var(--chart-neutral)" : catColor(i) }));
  const total = rows.reduce((a, r) => a + r.costUsd, 0);
  return <ShareBar ariaLabel={t("Reparto por modelo")} items={items} format={fmt.usd} footer={footer(total)} />;
}

