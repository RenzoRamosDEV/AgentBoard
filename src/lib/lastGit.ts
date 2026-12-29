/**
 * Último resumen de Git recibido, guardado en `localStorage` para pintarlo al abrir la pantalla
 * mientras se pide el actual (la caché de consultas solo vive hasta cerrar la app). Se guarda por
 * «forma» de la petición (periodo, agentes y proyectos) y no por sus fechas, que cambian cada día.
 */
import type { Filter, GitOverview } from "./api";
import type { Period } from "./period";

const KEY = "agentboard.git.last";
/** Peticiones distintas que se recuerdan; las más antiguas se descartan. */
const MAX_ENTRIES = 6;

type Saved = Record<string, GitOverview>;

/** `localStorage` puede no existir o fallar (almacenamiento bloqueado). */
function browserStorage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export function lastGitKey(period: Period, filter: Filter): string {
  const range = period.kind === "custom" ? [period.from, period.to] : period.kind;
  return JSON.stringify([range, filter.agents ?? "*", filter.projects ?? "*"]);
}

function read(storage: Storage | null): Saved {
  try {
    const parsed: unknown = JSON.parse(storage?.getItem(KEY) ?? "{}");
    return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? (parsed as Saved) : {};
  } catch {
    return {};
  }
}

export function loadLastGit(key: string, storage: Storage | null = browserStorage()): GitOverview | null {
  const g = read(storage)[key];
  // Un guardado de otra versión o dañado no debe tumbar la pantalla.
  return g && Array.isArray(g.daily) && Array.isArray(g.skipped) ? g : null;
}

/** Último guardado: la caché de consultas conserva la referencia si la respuesta no cambió. */
let lastSaved: { key: string; data: GitOverview; storage: Storage | null } | null = null;

/**
 * Guarda `data` para `key`. Leer, convertir y escribir `localStorage` es síncrono y caro: si es
 * la misma clave y el mismo objeto que el último guardado (respuesta igual), no hace nada.
 */
export function saveLastGit(key: string, data: GitOverview, storage: Storage | null = browserStorage()): void {
  if (lastSaved && lastSaved.key === key && lastSaved.data === data && lastSaved.storage === storage) return;
  lastSaved = { key, data, storage };
  const saved = read(storage);
  delete saved[key];
  const entries = Object.entries({ ...saved, [key]: data }).slice(-MAX_ENTRIES);
  try {
    storage?.setItem(KEY, JSON.stringify(Object.fromEntries(entries)));
  } catch {
    // Sin espacio o almacenamiento bloqueado: solo se pierde el atajo.
  }
}
