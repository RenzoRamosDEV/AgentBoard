import { tzName, type ActivityDay, type ActivityReport, type BreakdownRow, type Filter, type Point, type SeriesPoint, type Summary } from "./api";
import { filterKey } from "./query";

export interface DashboardData {
  /** Filtro con el que se cargó (para rellenar días sin actividad). */
  filter: Filter;
  summary: Summary;
  agents: BreakdownRow[];
  daily: Point[];
  /** Coste por hora local, para el reparto por hora del día. */
  hourly: Point[];
  dailyByAgent: SeriesPoint[];
  dailyByModel: SeriesPoint[];
  /** Por proyecto, o por rama si hay un solo proyecto seleccionado. */
  dailyByProject: SeriesPoint[];
  dailyByTool: SeriesPoint[];
  month: Point[];
  projects: BreakdownRow[];
  /** Solo con un proyecto seleccionado. */
  branches: BreakdownRow[] | null;
  models: BreakdownRow[];
  activity: ActivityReport;
  activityDaily: ActivityDay[];
  tools: BreakdownRow[];
  commands: BreakdownRow[];
  skills: BreakdownRow[];
  mcp: BreakdownRow[];
  agentTypes: BreakdownRow[];
  /** Periodo anterior, solo con la comparación activa. */
  prev: PrevData | null;
}

export interface PrevData {
  filter: Filter;
  summary: Summary;
  daily: Point[];
  projects: BreakdownRow[];
}

/** Un apartado del Resumen: el nombre de su campo. */
export type DashboardSection = Exclude<keyof DashboardData, "filter">;

/** Los apartados `S` del Resumen y el filtro con el que se cargaron. */
export type DashboardPart<S extends DashboardSection> = Pick<DashboardData, S | "filter">;

/** Lo que devuelve `get_dashboard_snapshot`: solo los apartados pedidos, sin los filtros. */
export type DashboardSnapshot = Partial<Omit<DashboardData, "filter" | "prev"> & { prev: Omit<PrevData, "filter"> }>;

type Invoke = (cmd: string, args: Record<string, unknown>) => Promise<unknown>;

/**
 * Los apartados `sections` del Resumen en una sola petición, sobre un mismo estado de los datos.
 * `monthFrom` es el inicio del mes en curso en la hora local (el gasto del mes ignora el periodo).
 */
export async function loadDashboard<S extends DashboardSection>(
  invoke: Invoke,
  filter: Filter,
  singleProject: string | null,
  prevFilter: Filter | null,
  monthFrom: number,
  sections: readonly S[],
): Promise<DashboardPart<S>> {
  const { prev, branches, ...rest } = (await invoke("get_dashboard_snapshot", {
    request: { filter, tz: tzName(), monthFrom, branchView: !!singleProject, previous: prevFilter, sections },
  })) as DashboardSnapshot;
  const data: Partial<DashboardData> = { ...rest, filter };
  const wants = (s: DashboardSection) => (sections as readonly DashboardSection[]).includes(s);
  // El backend omite estos dos cuando no aplican (sin proyecto único, sin comparación).
  if (wants("branches")) data.branches = branches ?? null;
  if (wants("prev")) data.prev = prev && prevFilter ? { ...prev, filter: prevFilter } : null;
  return data as DashboardPart<S>;
}

/** Clave del Resumen en la caché de consultas (los apartados, sin orden ni repetidos). */
export function dashboardKey(filter: Filter, singleProject: string | null, prevFilter: Filter | null, monthFrom: number, sections: readonly DashboardSection[]): string {
  const parts = [...new Set(sections)].sort().join(",");
  return `${filterKey(filter)}|${singleProject ?? ""}|${prevFilter ? filterKey(prevFilter) : "-"}|${monthFrom}|${parts}`;
}
