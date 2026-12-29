/**
 * Estado de los datos que solo pintan la barra superior (última actualización) y la lateral
 * (archivos vigilados). Va fuera del estado de la app para que cada aviso de datos repinte solo
 * esas barras y no toda la estructura con la pantalla activa.
 */
import { useSyncExternalStore } from "react";

export interface DataStatus {
  lastUpdate: number | null;
  watchedFiles: number | null;
}

export interface DataStatusStore {
  get(): DataStatus;
  /** Cambia los campos dados; si ninguno cambia no avisa. */
  set(patch: Partial<DataStatus>): void;
  subscribe(listener: () => void): () => void;
}

export function createDataStatus(): DataStatusStore {
  let state: DataStatus = { lastUpdate: null, watchedFiles: null };
  const listeners = new Set<() => void>();
  return {
    get: () => state,
    set(patch) {
      const changed = (Object.keys(patch) as (keyof DataStatus)[]).some((k) => patch[k] !== state[k]);
      if (!changed) return;
      state = { ...state, ...patch };
      listeners.forEach((l) => l());
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

/** Un campo del estado de los datos; solo repinta cuando cambia ese campo. */
export function useDataStatus<K extends keyof DataStatus>(store: DataStatusStore, key: K): DataStatus[K] {
  const read = () => store.get()[key];
  return useSyncExternalStore(store.subscribe, read, read);
}
