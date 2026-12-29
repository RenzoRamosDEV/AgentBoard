import { getLang, LOCALES, t } from "./i18n";
// Cifras al estilo $1,234.56 · 21.3K · 97.6%; los textos van en español.
const usd2 = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD", minimumFractionDigits: 2, maximumFractionDigits: 2 });
const usd4 = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD", maximumFractionDigits: 4 });
const usd3 = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD", minimumFractionDigits: 3, maximumFractionDigits: 3 });
const int = new Intl.NumberFormat("en-US");
const compact = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 });
const pct = new Intl.NumberFormat("en-US", { style: "percent", maximumFractionDigits: 1 });
const locale = () => LOCALES[getLang()];

/**
 * Formatos de fecha reutilizados: crear un `Intl.DateTimeFormat` (lo que hace por dentro cada
 * `toLocale*String` con opciones) es caro. Uno por idioma y tipo; al cambiar el idioma se usa
 * (o se crea) el del nuevo, con la misma salida que `toLocale*String`.
 */
const DATE_OPTIONS = {
  date: { day: "numeric", month: "short", year: "numeric" },
  monthYear: { month: "short", year: "numeric" },
  month: { month: "long" },
  dateTime: { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" },
  time: { hour: "2-digit", minute: "2-digit" },
  day: { day: "numeric", month: "short" },
  weekday: { weekday: "short" },
} satisfies Record<string, Intl.DateTimeFormatOptions>;
const dateFormats = new Map<string, Intl.DateTimeFormat>();
const dateFormat = (kind: keyof typeof DATE_OPTIONS, ts: number) => {
  const loc = locale();
  const key = `${loc}|${kind}`;
  let f = dateFormats.get(key);
  if (!f) dateFormats.set(key, (f = new Intl.DateTimeFormat(loc, DATE_OPTIONS[kind])));
  return f.format(ts);
};

export const fmt = {
  usd: (n: number) => (n !== 0 && Math.abs(n) < 0.01 ? usd4 : usd2).format(n),
  /** Importe pequeño con tres decimales: «$0.016». */
  usd3: (n: number) => usd3.format(n),
  int: (n: number) => int.format(n),
  compact: (n: number) => compact.format(n),
  /** Importe corto para las marcas de un eje: «$250», «$2.50», «$1.5K», «$15K». */
  usdAxis: (n: number) =>
    n >= 1000 ? `$${compact.format(n)}` : Number.isInteger(n) ? `$${n}` : `$${n.toFixed(2)}`,
  pct: (n: number) => pct.format(n),
  date: (ts: number) => dateFormat("date", ts),
  monthYear: (ts: number) => dateFormat("monthYear", ts),
  monthYearLong: (ts: number) => `${dateFormat("month", ts)} ${new Date(ts).getFullYear()}`,
  dateTime: (ts: number) => dateFormat("dateTime", ts),
  time: (ts: number) => dateFormat("time", ts),
  /** Duración legible: «< 1 min», «42 min», «2 h 35 min». */
  duration: (ms: number) => {
    const min = Math.round(ms / 60_000);
    if (min < 1) return "< 1 min";
    if (min < 60) return `${min} min`;
    const h = Math.floor(min / 60);
    return min % 60 ? `${h} h ${String(min % 60).padStart(2, "0")} min` : `${h} h`;
  },
  /** Milisegundos como «180 ms», «2.1 s», «2 m 10 s». */
  ms: (ms: number) => {
    if (ms < 1000) return `${Math.round(ms)} ms`;
    if (ms < 60_000) return `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)} s`;
    const s = Math.round(ms / 1000);
    return `${Math.floor(s / 60)} m ${String(s % 60).padStart(2, "0")} s`;
  },
  /** Tokens con unidad separada: «950», «141 k», «9.2 M», «1.5 B». */
  tokens: (n: number) => {
    const units: [number, string][] = [
      [1e9, "B"],
      [1e6, "M"],
      [1e3, "k"],
    ];
    const hit = units.find(([v]) => Math.abs(n) >= v);
    if (!hit) return int.format(n);
    const x = n / hit[0];
    return `${x >= 10 ? Math.round(x) : Math.round(x * 10) / 10} ${hit[1]}`;
  },
  /** Fecha de un commit: «hoy 20:41», «ayer 17:20» o «11 dic 12:30». */
  commitDate: (ts: number, now = Date.now()) => {
    const d = new Date(ts);
    const n = new Date(now);
    const dayStart = (x: Date, back = 0) => new Date(x.getFullYear(), x.getMonth(), x.getDate() - back).getTime();
    const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
    if (ts >= dayStart(n)) return t("hoy {hora}", { hora: hm });
    if (ts >= dayStart(n, 1)) return t("ayer {hora}", { hora: hm });
    return `${dateFormat("day", ts).replace(".", "")} ${hm}`;
  },
  day: (ts: number) => dateFormat("day", ts),
  /** Día de la semana corto en el idioma de la interfaz, sin el punto de pt y fr: «dom», «Sun», «dim». */
  weekday: (ts: number) => dateFormat("weekday", ts).replace(".", ""),
  bytes: (n: number) => {
    const units = ["B", "KB", "MB", "GB"];
    let i = 0;
    while (n >= 1024 && i < units.length - 1) {
      n /= 1024;
      i++;
    }
    return `${n.toFixed(i ? 1 : 0)} ${units[i]}`;
  },
};

/** Etiqueta y color (token CSS) de cada actividad, en el orden en que se muestran. */
export const ACTIVITIES: Record<string, { label: string; color: string }> = {
  coding: { label: "Coding", color: "var(--act-coding)" },
  exploration: { label: "Exploration", color: "var(--act-exploration)" },
  testing: { label: "Testing", color: "var(--act-testing)" },
  delegation: { label: "Delegation", color: "var(--act-delegation)" },
  conversation: { label: "Conversation", color: "var(--act-conversation)" },
  build: { label: "Build/Deploy", color: "var(--act-build)" },
  feature: { label: "Feature Dev", color: "var(--act-feature)" },
  debugging: { label: "Debugging", color: "var(--act-debugging)" },
  git: { label: "Git", color: "var(--act-git)" },
  brainstorming: { label: "Brainstorming", color: "var(--act-brainstorming)" },
  shell: { label: "Shell", color: "var(--act-build)" },
  research: { label: "Research", color: "var(--act-exploration)" },
  other: { label: "General", color: "var(--act-general)" },
};

/** Color por posición para series sin color propio (modelos, proyectos, herramientas). */
export const paletteColor = (index: number) => `var(--palette-${(index % 8) + 1})`;

export const activityLabel = (key: string) => ACTIVITIES[key]?.label ?? key;
export const activityColor = (key: string) => ACTIVITIES[key]?.color ?? "var(--act-general)";

/** Familias de otros proveedores y cómo se escriben. */
const FAMILIES: Record<string, string> = { gpt: "GPT", gemini: "Gemini", deepseek: "DeepSeek", glm: "GLM", grok: "Grok", qwen: "Qwen", kimi: "Kimi", mistral: "Mistral", codestral: "Codestral", llama: "Llama" };

/** Palabra de un identificador de modelo: versiones (`v3`, `k2`) en mayúscula y el resto capitalizado. */
const word = (w: string) => (/^[a-z]\d/.test(w) ? w.toUpperCase() : w.charAt(0).toUpperCase() + w.slice(1));

/**
 * Nombre legible de un modelo: `claude-opus-5-5` → `Opus 5.5`, `gpt-5-codex` → `GPT-5 Codex`,
 * `gemini-2.5-pro` → `Gemini 2.5 Pro`, `deepseek-v3` → `DeepSeek V3`. Lo que no reconoce, tal cual.
 */
export function modelName(id: string): string {
  const other = id.match(/^([a-z]+)-(.+)$/);
  if (other && FAMILIES[other[1]] && /^[a-z0-9.-]+$/.test(other[2])) {
    const [first, ...rest] = other[2].split("-");
    // OpenAI escribe la versión unida con guion: GPT-5, GPT-4.1.
    const head = other[1] === "gpt" && /^\d/.test(first) ? `GPT-${first}` : `${FAMILIES[other[1]]} ${word(first)}`;
    return [head, ...rest.map(word)].join(" ");
  }
  const m = id.match(/^claude-(?:(\d+)-(\d+)-)?([a-z]+)(?:-(\d+))?(?:-(\d+))?$/);
  if (!m) return id;
  const [, oldMajor, oldMinor, family, major, minor] = m;
  const name = family.charAt(0).toUpperCase() + family.slice(1);
  if (oldMajor) return `${name} ${oldMajor}.${oldMinor}`;
  return [name, [major, minor].filter(Boolean).join(".")].filter(Boolean).join(" ");
}
