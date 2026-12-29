/**
 * Caché de datos de la interfaz: la última respuesta de cada consulta por comando y filtro,
 * válida mientras no cambie la generación de los datos (avisos `data:changed`/`ingest://done`
 * y ajustes guardados). Al cambiar la generación solo se vuelven a pedir las consultas con
 * suscriptores (vistas montadas); las demás se piden al volver a suscribirse, mostrando antes
 * el dato anterior. Sin escucha del foco: recuperar la ventana no vuelve a pedir nada. Con la
 * ventana oculta (`setHidden(true)`) los avisos solo dejan obsoleto lo cargado: al volver a ser
 * visible se piden una vez las consultas montadas que quedaron obsoletas.
 *
 * Las consultas que no dependen de los registros de los agentes (cuenta y perfil de GitHub,
 * versión…) se marcan `live: false`: los avisos de datos no las dejan obsoletas; solo
 * `invalidateAll` (ajustes guardados, cuenta conectada…), `invalidate` («Reintentar») o el paso
 * de su `staleMs`, que se comprueba con cada aviso mientras están montadas.
 */
import { useCallback, useRef, useSyncExternalStore } from "react";
import type { Filter } from "./api";
import { jsonEqual } from "./jsonEqual";

export interface QuerySnapshot<T = unknown> {
  data: T | undefined;
  error: string | null;
}

type Fetcher = () => Promise<unknown>;

export interface QueryOptions {
  /** Se vuelve a pedir con cada aviso de datos (por defecto); `false`, solo al invalidar o caducar. */
  live?: boolean;
  /** Tiempo tras el que el dato caduca aunque no cambie nada (por defecto, el de la caché). */
  staleMs?: number;
}

interface Entry {
  snap: QuerySnapshot;
  /** Generación del dato guardado (−1 sin dato); de `epoch` en las entradas no vivas. */
  dataGeneration: number;
  live: boolean;
  staleMs: number;
  fetchedAt: number;
  /** Generación de la petición en curso (−1 sin petición). */
  inflightGeneration: number;
  /** Petición en curso (se resuelve al llegar la respuesta o el error). */
  inflight: Promise<void> | null;
  fetcher: Fetcher;
  listeners: Set<() => void>;
  lastUsed: number;
}

export interface QueryStore {
  snapshot(id: string): QuerySnapshot;
  /** Se suscribe a `id` y lo pide si no está fresco; devuelve la baja. */
  subscribe(id: string, fetcher: Fetcher, listener: () => void, options?: QueryOptions): () => void;
  generation(): number;
  /** Nueva generación de datos: siempre avanza, aunque `g` no sea mayor que la actual. */
  setGeneration(g: number): void;
  /** Ajustes guardados: todo lo cargado queda obsoleto. */
  invalidateAll(): void;
  /**
   * «Reintentar»: solo `id` queda obsoleto y se vuelve a pedir si está montado. La promesa se
   * resuelve al terminar esa petición (aunque la respuesta sea igual y no se avise a nadie).
   */
  invalidate(id: string): Promise<void>;
  /** Olvida todo lo cargado (aislamiento entre tests). */
  clear(): void;
  onGeneration(listener: () => void): () => void;
  /** Ventana oculta: no pide nada ni avisa de la generación hasta volver a ser visible. */
  setHidden(hidden: boolean): void;
  /** Peticiones aún sin respuesta (indicador de actividad de la barra superior). */
  pending(): number;
  onPending(listener: () => void): () => void;
}

const EMPTY: QuerySnapshot = { data: undefined, error: null };

export function createQueryStore({ now = () => Date.now(), maxEntries = 64, staleMs = 600_000 }: { now?: () => number; maxEntries?: number; staleMs?: number } = {}): QueryStore {
  const entries = new Map<string, Entry>();
  const generationListeners = new Set<() => void>();
  const pendingListeners = new Set<() => void>();
  let inFlight = 0;
  const setInFlight = (n: number) => {
    inFlight = n;
    pendingListeners.forEach((l) => l());
  };
  let gen = 0;
  /** Generación de las entradas no vivas: solo avanza con `invalidateAll`. */
  let epoch = 0;
  let tick = 0;
  let hidden = false;
  /** Cambió la generación con la ventana oculta: falta avisar a sus oyentes. */
  let missed = false;

  /** Generación con la que se compara cada entrada: la de los datos o, si no es viva, la de los ajustes. */
  const target = (e: Entry) => (e.live ? gen : epoch);
  const fresh = (e: Entry) => e.dataGeneration === target(e) && now() - e.fetchedAt < e.staleMs;

  const publish = (e: Entry, snap: QuerySnapshot) => {
    e.snap = snap;
    e.listeners.forEach((l) => l());
  };

  const load = (e: Entry) => {
    if (hidden || fresh(e) || e.inflightGeneration === target(e)) return;
    const g = target(e);
    e.inflightGeneration = g;
    setInFlight(inFlight + 1);
    const p = e.fetcher()
      .finally(() => setInFlight(inFlight - 1))
      .then(
      (data) => {
        if (e.inflightGeneration === g) e.inflightGeneration = -1;
        if (g < e.dataGeneration) return;
        e.dataGeneration = g;
        e.fetchedAt = now();
        // Misma respuesta que la guardada (y sin error que borrar): se conserva la referencia
        // anterior y no se avisa, para que la vista no se vuelva a pintar por nada.
        if (e.snap !== EMPTY && e.snap.error === null && jsonEqual(data, e.snap.data)) return;
        publish(e, { data, error: null });
      },
      (err) => {
        if (e.inflightGeneration === g) e.inflightGeneration = -1;
        if (g < e.dataGeneration) return;
        publish(e, { data: e.snap.data, error: String(err) });
      },
    );
    const done: Promise<void> = p.then(() => {
      if (e.inflight === done) e.inflight = null;
    });
    e.inflight = done;
  };

  const evict = () => {
    if (entries.size <= maxEntries) return;
    const idle = [...entries].filter(([, e]) => !e.listeners.size).sort(([, a], [, b]) => a.lastUsed - b.lastUsed);
    for (const [id] of idle) {
      if (entries.size <= maxEntries) break;
      entries.delete(id);
    }
  };

  const loadMounted = () => {
    for (const e of entries.values()) if (e.listeners.size) load(e);
  };

  const bump = () => {
    if (hidden) {
      missed = true;
      return;
    }
    loadMounted();
    generationListeners.forEach((l) => l());
  };

  return {
    snapshot: (id) => entries.get(id)?.snap ?? EMPTY,
    subscribe(id, fetcher, listener, options = {}) {
      const live = options.live ?? true;
      let e = entries.get(id);
      if (!e) {
        e = { snap: EMPTY, dataGeneration: -1, live, staleMs, fetchedAt: 0, inflightGeneration: -1, inflight: null, fetcher, listeners: new Set(), lastUsed: 0 };
        entries.set(id, e);
      }
      const entry = e;
      if (entry.live !== live) {
        // Cambia el contador con el que se compara: lo guardado queda obsoleto.
        entry.live = live;
        entry.dataGeneration = -1;
        entry.inflightGeneration = -1;
      }
      entry.staleMs = options.staleMs ?? staleMs;
      entry.fetcher = fetcher;
      entry.lastUsed = ++tick;
      entry.listeners.add(listener);
      load(entry);
      evict();
      return () => {
        entry.listeners.delete(listener);
        entry.lastUsed = ++tick;
        evict();
      };
    },
    generation: () => gen,
    setGeneration(g) {
      gen = Math.max(g, gen + 1);
      bump();
    },
    invalidateAll() {
      gen += 1;
      epoch += 1;
      bump();
    },
    invalidate(id) {
      const e = entries.get(id);
      if (!e) return Promise.resolve();
      e.dataGeneration = -1;
      e.inflightGeneration = -1;
      if (!e.listeners.size) return Promise.resolve();
      load(e);
      return e.inflight ?? Promise.resolve();
    },
    setHidden(h) {
      const shown = hidden && !h;
      hidden = h;
      if (!shown) return;
      loadMounted();
      if (missed) generationListeners.forEach((l) => l());
      missed = false;
    },
    clear: () => entries.clear(),
    pending: () => inFlight,
    onPending(listener) {
      pendingListeners.add(listener);
      return () => pendingListeners.delete(listener);
    },
    onGeneration(listener) {
      generationListeners.add(listener);
      return () => generationListeners.delete(listener);
    },
  };
}

/** Clave de un filtro: campos en orden fijo; sin filtro de agentes (`*`) no es lo mismo que ninguno (`[]`). */
export function filterKey(f: Filter): string {
  const list = (xs?: (string | number)[]) => xs ?? "*";
  return JSON.stringify([f.from ?? null, f.to ?? null, list(f.agents), list(f.projects)]);
}

/** Opciones de las consultas que no dependen de los registros de los agentes. */
export const NOT_LIVE: QueryOptions = { live: false };

/** La caché de la ventana principal. */
export const queryStore = createQueryStore();

/**
 * Datos de `cmd` para `key` (p. ej. `filterKey(filter)`), pedidos con `fetcher` si no están
 * frescos. `options.live: false` para lo que no cambia con los avisos de datos.
 */
export function useQuery<T>(cmd: string, key: string, fetcher: () => Promise<T>, options?: QueryOptions & { store?: QueryStore }): QuerySnapshot<T> {
  const store = options?.store ?? queryStore;
  const live = options?.live;
  const stale = options?.staleMs;
  const id = `${cmd}|${key}`;
  const latest = useRef(fetcher);
  latest.current = fetcher;
  const subscribe = useCallback((cb: () => void) => store.subscribe(id, () => latest.current(), cb, { live, staleMs: stale }), [store, id, live, stale]);
  const read = () => store.snapshot(id) as QuerySnapshot<T>;
  return useSyncExternalStore(subscribe, read, read);
}

/** Vuelve a pedir la consulta `cmd` con clave `key` (el botón «Reintentar» de una tarjeta). */
export const retryQuery = (cmd: string, key: string, store: QueryStore = queryStore) => store.invalidate(`${cmd}|${key}`);

/** Generación de datos actual; cambia con cada aviso de datos y al guardar los ajustes. */
export function useGeneration(store: QueryStore = queryStore): number {
  return useSyncExternalStore(store.onGeneration, store.generation, store.generation);
}
