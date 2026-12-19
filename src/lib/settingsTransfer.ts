/**
 * Exportar e importar ajustes en un JSON versionado con una lista explícita de campos: la
 * cuenta de GitHub (usuario, correos, token), la caché («Solo en memoria», «Conservar el
 * historial») y cualquier campo desconocido se quedan fuera, al exportar y al importar.
 */
import type { Language, ScopedBudget, Settings, SettingsPatch } from "./api";
import type { ThemeId } from "./accent";
import { isRainbow } from "./rainbow";

export const FORMAT = "agentboard-settings";
export const VERSION = 1;
/** Igual que el límite del backend al guardar la copia: un archivo de ajustes real ocupa unos pocos KB. */
export const MAX_FILE_CHARS = 1_048_576;

const LANGUAGES: Language[] = ["system", "es", "en", "pt", "fr"];
const THEMES: ThemeId[] = ["piedra", "oscuro"];

export interface SettingsFile {
  format: typeof FORMAT;
  version: typeof VERSION;
  settings: SettingsPatch;
}

/** Ajustes que viajan en el archivo; los presupuestos por proyecto, solo si se piden (usan rutas de este equipo). */
export function exportSettings(s: Settings, { projectBudgets = false }: { projectBudgets?: boolean } = {}): SettingsFile {
  return {
    format: FORMAT,
    version: VERSION,
    settings: {
      language: s.language,
      theme: s.theme,
      accent: s.accent,
      monthlyBudget: s.monthlyBudget,
      dailyBudget: s.dailyBudget,
      budgets: s.budgets.filter((b) => projectBudgets || b.kind === "agent"),
      alertAt80: s.alertAt80,
      alertAt100: s.alertAt100,
      trayShowsToday: s.trayShowsToday,
    },
  };
}

/** `error` es una clave de traducción; `field` rellena su `{campo}`. */
export type Parsed = { ok: true; patch: SettingsPatch } | { ok: false; error: string; field?: string };

const bad = (error: string, field?: string): Parsed => (field ? { ok: false, error, field } : { ok: false, error });
const isObject = (x: unknown): x is Record<string, unknown> => typeof x === "object" && x !== null && !Array.isArray(x);
const isUsd = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x) && x > 0;
const isNullableUsd = (x: unknown): x is number | null => x === null || isUsd(x);

function budgetOf(x: unknown): ScopedBudget | null {
  if (!isObject(x)) return null;
  const { kind, key, label, monthly } = x;
  if ((kind !== "project" && kind !== "agent") || typeof key !== "string" || !key || typeof label !== "string" || !isUsd(monthly)) return null;
  return { kind, key, label, monthly };
}

/**
 * Valida el texto de un archivo de ajustes: todo o nada. Solo se leen los campos conocidos y
 * los que falten se dejan como están; un campo conocido con un valor inválido rechaza el archivo.
 */
export function parseSettings(text: string): Parsed {
  if (text.length > MAX_FILE_CHARS) return bad("El archivo es demasiado grande.");
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return bad("El archivo no es un JSON válido.");
  }
  if (!isObject(raw) || raw.format !== FORMAT || !isObject(raw.settings)) return bad("No es un archivo de ajustes de AgentBoard.");
  if (raw.version !== VERSION) return bad("La versión del archivo no es compatible.");
  const s = raw.settings;
  const patch: SettingsPatch = {};
  const check = (field: string, ok: boolean, set: () => void) => {
    if (field in s && s[field] !== undefined) {
      if (!ok) throw new Error(field);
      set();
    }
  };
  try {
    check("language", LANGUAGES.includes(s.language as Language), () => (patch.language = s.language as Language));
    check("theme", THEMES.includes(s.theme as ThemeId), () => (patch.theme = s.theme as ThemeId));
    check("accent", typeof s.accent === "string" && (isRainbow(s.accent) || /^#[0-9a-fA-F]{6}$/.test(s.accent)), () => (patch.accent = s.accent as string));
    check("monthlyBudget", isNullableUsd(s.monthlyBudget), () => (patch.monthlyBudget = s.monthlyBudget as number | null));
    check("dailyBudget", isNullableUsd(s.dailyBudget), () => (patch.dailyBudget = s.dailyBudget as number | null));
    for (const flag of ["alertAt80", "alertAt100", "trayShowsToday"] as const)
      check(flag, typeof s[flag] === "boolean", () => (patch[flag] = s[flag] as boolean));
    check("budgets", Array.isArray(s.budgets) && s.budgets.every((b) => budgetOf(b)), () => (patch.budgets = (s.budgets as unknown[]).map((b) => budgetOf(b)!)));
  } catch (e) {
    return bad("El valor de «{campo}» no es válido.", (e as Error).message);
  }
  if (!Object.keys(patch).length) return bad("El archivo no contiene ajustes que importar.");
  return { ok: true, patch };
}

export const hasProjectBudgets = (patch: SettingsPatch) => !!patch.budgets?.some((b) => b.kind === "project");

/**
 * Parche listo para guardar. Los presupuestos de agente del archivo sustituyen a los actuales;
 * los de proyecto (rutas de otro equipo) solo si `includeProjects`: si no, se conservan los de
 * este equipo.
 */
export function resolvePatch(patch: SettingsPatch, current: ScopedBudget[], includeProjects: boolean): SettingsPatch {
  if (!patch.budgets) return patch;
  const projects = (includeProjects ? patch.budgets : current).filter((b) => b.kind === "project");
  return { ...patch, budgets: [...projects, ...patch.budgets.filter((b) => b.kind === "agent")] };
}
