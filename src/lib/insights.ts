/** Texto, severidad y acción de cada aviso del backend (`get_insights`). */
import type { Finding, Severity } from "./api";
import { fmt } from "./format";
import { msg, t } from "./i18n";
import type { ScreenId } from "./nav";

const num = (x: unknown) => (typeof x === "number" ? x : 0);
const str = (x: unknown) => (typeof x === "string" ? x : String(x ?? ""));
const pct0 = (share: unknown) => `${Math.round(num(share) * 100)}%`;
const pct1 = (share: unknown) => `${(num(share) * 100).toFixed(1)}%`;

type Texts = (p: Record<string, unknown>) => { title: string; text: string };

const TEXTS: Record<string, Texts> = {
  compactions: (p) => ({
    title: t("Compactaciones frecuentes"),
    text: t("{n} sesiones con 3 o más compactaciones; la peor ({max}) en {place}. Divide la tarea o delega en subagentes.", {
      n: num(p.n),
      max: num(p.max),
      place: [p.project, p.branch].filter(Boolean).map(str).join(" · ") || t("(sin proyecto)"),
    }),
  }),
  expensive_model: (p) => ({
    title: t("Modelo caro para tareas sencillas"),
    text: t("El {share} del gasto en exploración y conversación ({cost}) va a {model}. Con {cheaper} costaría ≈ {saving} menos.", {
      share: pct0(p.share),
      cost: fmt.usd(num(p.cost)),
      model: str(p.model),
      cheaper: str(p.cheaper),
      saving: fmt.usd(num(p.saving)),
    }),
  }),
  tool_errors: (p) => ({
    title: t("{tool} falla a menudo", { tool: str(p.tool) }),
    text: t("{tool} falla en el {rate} de sus llamadas ({errors} de {calls}).", {
      tool: str(p.tool),
      rate: pct0(p.rate),
      errors: fmt.int(num(p.errors)),
      calls: fmt.int(num(p.calls)),
    }),
  }),
  spend_spike: (p) => ({
    title: t("Pico de gasto"),
    text: t("{cost} el {day}, {times}× la media diaria ({mean}).", {
      cost: fmt.usd(num(p.cost)),
      day: fmt.day(num(p.ts)),
      times: num(p.times).toFixed(1),
      mean: fmt.usd(num(p.mean)),
    }),
  }),
  cache_drop: (p) => ({
    title: t("Baja el acierto de caché"),
    text: t("Ha bajado {pp} puntos frente al periodo anterior ({before} → {now}).", {
      pp: num(p.pp).toFixed(1),
      before: pct1(p.before),
      now: pct1(p.now),
    }),
  }),
  unpriced_models: (p) => ({
    title: t("Modelos sin precio"),
    text: t("{calls} llamadas de {models} cuentan como $0.", { calls: fmt.int(num(p.calls)), models: str(p.models) }),
  }),
};

/** Título y texto traducidos; los tipos sin texto propio muestran el mensaje del backend. */
export function insightText(f: Finding): { title: string; text: string } {
  return TEXTS[f.kind]?.(f.params) ?? { title: f.message, text: "" };
}

const ACTIONS: Record<string, ScreenId> = {
  tool_errors: "tools",
  expensive_model: "model",
  cache_drop: "model",
  compactions: "projects",
  spend_spike: "daily",
  unpriced_models: "pricing",
  unpriced: "pricing",
};

/** Pantalla relacionada con el aviso, si la hay. */
export const insightAction = (kind: string): ScreenId | null => ACTIONS[kind] ?? null;

const SEVERITY: Record<Severity, string> = { critical: msg("Alerta"), warn: msg("Aviso"), info: msg("Info"), good: msg("Bien") };

export const severityLabel = (s: Severity) => t(SEVERITY[s]);
