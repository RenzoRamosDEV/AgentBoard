/** Aplica el acento a la raíz del documento y recuerda el último usado en el equipo. */
import { accentSet, DEFAULT_ACCENT, parseHex, type AccentSet } from "./accent";

export const ACCENT_KEY = "agentboard.accent";

type Root = { style: { setProperty(name: string, value: string): void } };
type Storage = { getItem(k: string): string | null; setItem(k: string, v: string): void };

/** Pinta `hex` (ajustado a AA) en `--accent`/`--accent-ink`; los derivados los resuelve `color-mix`. */
export function applyAccent(hex: string, root: Root, storage: Storage | null): AccentSet {
  const set = accentSet(hex);
  root.style.setProperty("--accent", set.accent);
  root.style.setProperty("--accent-ink", set.ink);
  try {
    storage?.setItem(ACCENT_KEY, set.raw);
  } catch {
    // sin almacenamiento: el acento vale para esta sesión
  }
  return set;
}

/** El último acento usado en el equipo, para pintar antes de cargar los ajustes. */
export function initialAccent(storage: Storage | null): string {
  try {
    return parseHex(storage?.getItem(ACCENT_KEY) ?? "") ?? DEFAULT_ACCENT;
  } catch {
    return DEFAULT_ACCENT;
  }
}
