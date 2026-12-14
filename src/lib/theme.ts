/** Aplica el acento a la raíz del documento y recuerda el último usado en el equipo. */
import { accentSet, DEFAULT_ACCENT, parseHex, type AccentSet } from "./accent";
import { browserRainbowEnv, isRainbow, RAINBOW, startRainbow, type RainbowEnv } from "./rainbow";

export const ACCENT_KEY = "agentboard.accent";

type Root = { style: { setProperty(name: string, value: string): void } };
type Storage = { getItem(k: string): string | null; setItem(k: string, v: string): void };

let stopRainbow: (() => void) | null = null;

const paint = (hex: string, root: Root) => {
  const set = accentSet(hex);
  root.style.setProperty("--accent", set.accent);
  root.style.setProperty("--accent-ink", set.ink);
  return set;
};

/**
 * Pinta `value` (ajustado a AA) en `--accent`/`--accent-ink`; los derivados los resuelve `color-mix`.
 * Con `"rainbow"` el tono va cambiando con la hora hasta que se aplique otro acento.
 */
export function applyAccent(value: string, root: Root, storage: Storage | null, env: RainbowEnv = browserRainbowEnv()): AccentSet {
  stopRainbow?.();
  stopRainbow = null;
  let set: AccentSet;
  if (isRainbow(value)) {
    let current = accentSet(DEFAULT_ACCENT);
    stopRainbow = startRainbow((hex) => void (current = paint(hex, root)), env);
    set = { ...current, raw: RAINBOW };
  } else {
    set = paint(value, root);
  }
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
    const stored = storage?.getItem(ACCENT_KEY) ?? "";
    return isRainbow(stored) ? RAINBOW : (parseHex(stored) ?? DEFAULT_ACCENT);
  } catch {
    return DEFAULT_ACCENT;
  }
}
