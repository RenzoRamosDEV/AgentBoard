/** Aplica el tema y el acento a la raíz del documento y recuerda los últimos usados en el equipo. */
import { accentSet, DEFAULT_ACCENT, parseHex, type AccentSet, type ThemeId } from "./accent";
import { browserRainbowEnv, isRainbow, RAINBOW, startRainbow, type RainbowEnv } from "./rainbow";

export const ACCENT_KEY = "agentboard.accent";
export const THEME_KEY = "agentboard.theme";

type Root = { style: { setProperty(name: string, value: string): void } };
type ThemeRoot = { setAttribute(name: string, value: string): void };
type Storage = { getItem(k: string): string | null; setItem(k: string, v: string): void };

let stopRainbow: (() => void) | null = null;

/** Tope de acentos recordados: el arcoíris recorre unos 200 tonos por vuelta y tema. */
const MAX_SETS = 512;
const sets = new Map<string, AccentSet>();

/**
 * `accentSet` recordado por color y tema: el arcoíris repinta 10 veces por segundo y repite los
 * mismos tonos en cada vuelta, así que el ajuste de contraste (un bucle) se hace una vez por tono.
 */
export function cachedAccentSet(hex: string, theme: ThemeId): AccentSet {
  const key = `${theme}|${hex}`;
  let set = sets.get(key);
  if (!set) {
    if (sets.size >= MAX_SETS) sets.clear();
    sets.set(key, (set = accentSet(hex, theme)));
  }
  return set;
}

const paint = (hex: string, root: Root, theme: ThemeId) => {
  const set = cachedAccentSet(hex, theme);
  root.style.setProperty("--accent", set.accent);
  root.style.setProperty("--accent-ink", set.ink);
  return set;
};

/**
 * Pinta `value` (ajustado a AA sobre los fondos de `theme`) en `--accent`/`--accent-ink`; los derivados
 * los resuelve `color-mix`. Con `"rainbow"` el tono va cambiando con la hora hasta que se aplique otro acento.
 */
export function applyAccent(value: string, root: Root, storage: Storage | null, theme: ThemeId, env: RainbowEnv = browserRainbowEnv()): AccentSet {
  stopRainbow?.();
  stopRainbow = null;
  let set: AccentSet;
  if (isRainbow(value)) {
    let current = accentSet(DEFAULT_ACCENT, theme);
    stopRainbow = startRainbow((hex) => void (current = paint(hex, root, theme)), env);
    set = { ...current, raw: RAINBOW };
  } else {
    set = paint(value, root, theme);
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

const isTheme = (value: string | null | undefined): value is ThemeId => value === "piedra" || value === "oscuro";

/** Marca la raíz con `data-theme`; un valor desconocido se trata como el tema de siempre, `oscuro`. */
export function applyTheme(value: string, root: ThemeRoot, storage: Storage | null): ThemeId {
  const theme = isTheme(value) ? value : "oscuro";
  root.setAttribute("data-theme", theme);
  try {
    storage?.setItem(THEME_KEY, theme);
  } catch {
    // sin almacenamiento: el tema vale para esta sesión
  }
  return theme;
}

/** Aplica el tema y el acento ajustado a sus fondos. */
export function applyThemeAndAccent(theme: string, accent: string, root: Root & ThemeRoot, storage: Storage | null): AccentSet {
  return applyAccent(accent, root, storage, applyTheme(theme, root, storage));
}

/**
 * El tema del primer pintado, antes de leer los ajustes: el recordado; si no hay, un acento recordado
 * delata a quien ya usaba la app antes de los temas (`oscuro`); sin nada, es una instalación nueva.
 */
export function initialTheme(storage: Storage | null): ThemeId {
  try {
    const stored = storage?.getItem(THEME_KEY);
    if (isTheme(stored)) return stored;
    return storage?.getItem(ACCENT_KEY) != null ? "oscuro" : "piedra";
  } catch {
    return "piedra";
  }
}
