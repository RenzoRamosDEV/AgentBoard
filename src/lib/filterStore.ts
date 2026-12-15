/**
 * Filtro global (periodo, agentes y proyectos ocultos) fuera de React: cada
 * componente se suscribe solo a la parte que usa, así un cambio de filtro no vuelve a pintar
 * la app entera.
 */
import { useMemo, useSyncExternalStore } from "react";
import { api, type AgentRow, type Filter, type ProjectRow } from "./api";
import { isPeriod, periodRange, previousRange, type Period } from "./period";
import { filterKey, useGeneration, useQuery } from "./query";

export interface FilterState {
  period: Period;
  /** Se guardan los *ocultos*: un agente o proyecto nuevo aparece incluido por defecto. */
  hiddenAgents: ReadonlySet<string>;
  hiddenProjects: ReadonlySet<number>;
}

export interface Derived {
  filter: Filter;
  key: string;
  /** Mismo filtro de agentes y proyectos sobre el periodo anterior (no hay con «Todo» ni con un rango personalizado). */
  prevFilter: Filter | null;
}

type Storage = { getItem(k: string): string | null; setItem(k: string, v: string): void };

const PERIOD_KEY = "agentboard.period";
/** Agentes y proyectos ocultos de la sesión: solo se recuperan si el backend recrea la ventana. */
const HIDDEN_KEY = "agentboard.hidden";

const toggled = <T,>(set: ReadonlySet<T>, v: T) => {
  const next = new Set(set);
  if (next.has(v)) next.delete(v);
  else next.add(v);
  return next;
};

/** Ids de los agentes visibles; sin ocultos, ningún filtro (`undefined`). */
export function visibleAgents(hidden: ReadonlySet<string>, agents: AgentRow[]): string[] | undefined {
  return hidden.size ? agents.filter((a) => !hidden.has(a.id)).map((a) => a.id) : undefined;
}

function storedPeriod(storage: Storage | null): Period {
  try {
    const saved: unknown = JSON.parse(storage?.getItem(PERIOD_KEY) ?? "null");
    if (isPeriod(saved)) return saved;
  } catch {
    // sin almacenamiento o valor ilegible
  }
  return { kind: "30d" };
}

function storedHidden(storage: Storage | null): Pick<FilterState, "hiddenAgents" | "hiddenProjects"> {
  try {
    const saved = JSON.parse(storage?.getItem(HIDDEN_KEY) ?? "null") as { agents?: unknown; projects?: unknown } | null;
    const agents = saved?.agents;
    const projects = saved?.projects;
    if (Array.isArray(agents) && Array.isArray(projects) && agents.every((a) => typeof a === "string") && projects.every((p) => typeof p === "number"))
      return { hiddenAgents: new Set(agents), hiddenProjects: new Set(projects) };
  } catch {
    // sin almacenamiento o valor ilegible
  }
  return { hiddenAgents: new Set(), hiddenProjects: new Set() };
}

function saveHidden(storage: Storage | null, s: FilterState) {
  try {
    storage?.setItem(HIDDEN_KEY, JSON.stringify({ agents: [...s.hiddenAgents], projects: [...s.hiddenProjects] }));
  } catch {
    // sin almacenamiento: vale para esta sesión
  }
}

/** La ventana principal la recrea el backend con `?restore=1` tras liberarla en la bandeja. */
export const restoreRequested = (search: string) => new URLSearchParams(search).get("restore") === "1";

/**
 * `restoreHidden`: la ventana se recrea tras liberarla en la bandeja y vuelve con los agentes y
 * proyectos ocultos de antes; en un arranque normal empieza sin ocultos, como siempre.
 */
export function createFilterStore(storage: Storage | null, { restoreHidden = false }: { restoreHidden?: boolean } = {}) {
  const empty = { hiddenAgents: new Set<string>(), hiddenProjects: new Set<number>() };
  let state: FilterState = { period: storedPeriod(storage), ...(restoreHidden ? storedHidden(storage) : empty) };
  if (!restoreHidden) saveHidden(storage, state);
  const listeners = new Set<() => void>();
  let last: Derived | null = null;

  const set = (patch: Partial<FilterState>) => {
    state = { ...state, ...patch };
    if ("hiddenAgents" in patch || "hiddenProjects" in patch) saveHidden(storage, state);
    listeners.forEach((l) => l());
  };

  const subscribe = (l: () => void) => {
    listeners.add(l);
    return () => void listeners.delete(l);
  };

  return {
    get: () => state,
    subscribe,
    /** Avisa solo cuando cambia lo que devuelve `sel`. */
    watch<T>(sel: (s: FilterState) => T, l: () => void) {
      let prev = sel(state);
      return subscribe(() => {
        const next = sel(state);
        if (Object.is(next, prev)) return;
        prev = next;
        l();
      });
    },
    setPeriod(period: Period) {
      set({ period });
      try {
        storage?.setItem(PERIOD_KEY, JSON.stringify(period));
      } catch {
        // sin almacenamiento: vale para esta sesión
      }
    },
    toggleAgent: (id: string) => set({ hiddenAgents: toggled(state.hiddenAgents, id) }),
    showAllAgents: () => set({ hiddenAgents: new Set() }),
    toggleProject: (id: number) => set({ hiddenProjects: toggled(state.hiddenProjects, id) }),
    onlyProject: (id: number | null, all: number[]) => set({ hiddenProjects: new Set(id === null ? [] : all.filter((p) => p !== id)) }),
    /** El filtro de las consultas; el mismo objeto mientras no cambie su clave. */
    derive(range: { from?: number; to?: number }, agents: AgentRow[], projects: ProjectRow[], now = new Date()): Derived {
      const { hiddenAgents, hiddenProjects } = state;
      const filter: Filter = {
        ...range,
        agents: visibleAgents(hiddenAgents, agents),
        projects: hiddenProjects.size ? projects.filter((p) => !hiddenProjects.has(p.id)).map((p) => p.id) : undefined,
      };
      const prev = previousRange(state.period, now);
      const prevFilter = prev ? { ...filter, ...prev } : null;
      const key = filterKey(filter);
      if (last && last.key === key && (last.prevFilter ? filterKey(last.prevFilter) : null) === (prevFilter ? filterKey(prevFilter) : null))
        return last;
      last = { filter, key, prevFilter };
      return last;
    },
    /** El último filtro derivado (para exportar sin suscribirse). */
    current: () => last,
  };
}

export type FilterStore = ReturnType<typeof createFilterStore>;

const browserStorage = (): Storage | null => {
  try {
    return localStorage;
  } catch {
    return null;
  }
};

export const filterStore = createFilterStore(typeof localStorage === "undefined" ? null : browserStorage(), {
  restoreHidden: typeof location !== "undefined" && restoreRequested(location.search),
});

/** Una parte del estado del filtro; el componente solo se vuelve a pintar si cambia. */
export function useFilterState<T>(sel: (s: FilterState) => T): T {
  const read = () => sel(filterStore.get());
  return useSyncExternalStore(filterStore.subscribe, read, read);
}

const NO_AGENTS: AgentRow[] = [];
const NO_PROJECTS: ProjectRow[] = [];

/** Rango del periodo; con cada aviso de datos se recalcula (los periodos relativos avanzan al cambiar de día). */
export function useRange() {
  const period = useFilterState((s) => s.period);
  const generation = useGeneration();
  return useMemo(() => periodRange(period), [period, generation]);
}

/** Listas de agentes (del periodo) y proyectos (del periodo y los agentes visibles), de la caché. */
export function useLists() {
  const range = useRange();
  const hiddenAgents = useFilterState((s) => s.hiddenAgents);
  const agentsQ = useQuery("list_agents", filterKey(range), () => api.agents(range));
  const agents = agentsQ.data ?? NO_AGENTS;
  const scope: Filter = { ...range, agents: visibleAgents(hiddenAgents, agents) };
  const projectsQ = useQuery("list_projects", filterKey(scope), () => api.projects(scope));
  return { range, agents, projects: projectsQ.data ?? NO_PROJECTS, error: agentsQ.error ?? projectsQ.error };
}

/** El filtro activo y lo que de él depende; el mismo objeto mientras nada cambie. */
export function useFilter(): Derived & { agents: AgentRow[]; projects: ProjectRow[]; period: Period } {
  const { range, agents, projects } = useLists();
  const period = useFilterState((s) => s.period);
  useFilterState((s) => s.hiddenProjects);
  const derived = filterStore.derive(range, agents, projects);
  return useMemo(() => ({ ...derived, agents, projects, period }), [derived, agents, projects, period]);
}
