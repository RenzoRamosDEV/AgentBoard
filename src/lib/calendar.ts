/** Semanas del calendario de contribuciones (lunes a domingo) y sus etiquetas. */
import type { ContributionDay } from "./api";
import type { Lang } from "./i18n";

export interface CalendarCell {
  date: string;
  /** `null` = día futuro (celda vacía). */
  count: number | null;
}

const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
const mondayOf = (d: Date) => addDays(d, -((d.getDay() + 6) % 7));

/** `n` semanas terminando en la de `today`, cada una de lunes a domingo. */
export function weeks(days: ContributionDay[], n: number, today: Date): CalendarCell[][] {
  const counts = new Map(days.map((d) => [d.date, d.count]));
  const todayIso = iso(today);
  const first = addDays(mondayOf(today), -7 * (n - 1));
  return Array.from({ length: n }, (_, w) =>
    Array.from({ length: 7 }, (_, i) => {
      const date = iso(addDays(first, w * 7 + i));
      return { date, count: date > todayIso ? null : counts.get(date) ?? 0 };
    }),
  );
}

const MONTHS: Record<Lang, string[]> = {
  es: ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"],
  en: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
  pt: ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"],
  fr: ["janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc"],
};

const monthOf = (date: string) => Number(date.slice(5, 7)) - 1;

/** Nombre corto del mes en la columna de la semana cuyo lunes abre un mes nuevo. */
export function monthLabels(ws: CalendarCell[][], lang: Lang): { col: number; label: string }[] {
  const out: { col: number; label: string }[] = [];
  ws.forEach((w, col) => {
    const m = monthOf(w[0].date);
    if (col === 0 || m !== monthOf(ws[col - 1][0].date)) out.push({ col, label: MONTHS[lang][m] });
  });
  return out;
}

const DAYS: Record<Lang, [string, string, string]> = {
  es: ["L", "X", "V"],
  en: ["M", "W", "F"],
  pt: ["S", "Q", "S"],
  fr: ["L", "M", "V"],
};

/** Etiquetas de las filas lunes, miércoles y viernes. */
export function dayLabels(lang: Lang): string[] {
  const [mon, wed, fri] = DAYS[lang];
  return [mon, "", wed, "", fri, "", ""];
}
