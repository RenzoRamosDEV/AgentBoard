/** Semanas del calendario de contribuciones (lunes a domingo) y sus etiquetas. */
import type { ContributionDay } from "./api";
import type { Lang } from "./i18n";

export interface CalendarCell {
  date: string;
  /** `null` = fuera del año en curso o día futuro (celda vacía). */
  count: number | null;
}

const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
const mondayOf = (d: Date) => addDays(d, -((d.getDay() + 6) % 7));
const inYearUntil = (date: string, today: Date) => date.startsWith(`${today.getFullYear()}-`) && date <= iso(today);

/** Semanas (lunes a domingo) de la del 1 de enero a la del 31 de diciembre del año de `today`. */
export function yearWeeks(days: ContributionDay[], today: Date): CalendarCell[][] {
  const counts = new Map(days.map((d) => [d.date, d.count]));
  const year = today.getFullYear();
  const first = mondayOf(new Date(year, 0, 1));
  const last = mondayOf(new Date(year, 11, 31));
  const n = Math.round((last.getTime() - first.getTime()) / (7 * 86_400_000)) + 1;
  return Array.from({ length: n }, (_, w) =>
    Array.from({ length: 7 }, (_, i) => {
      const date = iso(addDays(first, w * 7 + i));
      return { date, count: inYearUntil(date, today) ? counts.get(date) ?? 0 : null };
    }),
  );
}

/** Contribuciones del año de `today` hasta hoy. */
export const yearTotal = (days: ContributionDay[], today: Date) => days.reduce((sum, d) => (inYearUntil(d.date, today) ? sum + d.count : sum), 0);

const MONTHS: Record<Lang, string[]> = {
  es: ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"],
  en: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
  pt: ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"],
  fr: ["janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc"],
};

const monthOf = (date: string) => Number(date.slice(5, 7)) - 1;

/** Nombre corto del mes en la columna de la semana cuyo lunes abre un mes nuevo; la primera, el mes de su domingo. */
export function monthLabels(ws: CalendarCell[][], lang: Lang): { col: number; label: string }[] {
  const out: { col: number; label: string }[] = [];
  let previous = -1;
  ws.forEach((w, col) => {
    const m = monthOf((col === 0 ? w[6] : w[0]).date);
    if (m !== previous) out.push({ col, label: MONTHS[lang][m] });
    previous = m;
  });
  return out;
}

/** Columnas mínimas entre dos etiquetas de la cabecera del mapa de calor para que no se solapen. */
const TICK_GAP = 3;

/** Etiquetas de la cabecera del mapa de calor: el mes donde empieza (o en la primera columna) y, por día, el número de cada lunes. */
export function heatTicks(cols: number[], weekly: boolean, lang: Lang): { col: number; label: string }[] {
  const dates = cols.map((ts) => new Date(ts));
  const opensMonth = (d: Date, col: number) => col > 0 && d.getMonth() !== dates[col - 1].getMonth();
  const starts = dates.flatMap((d, col) => (opensMonth(d, col) ? [col] : []));
  const firstFits = dates.length > 0 && !(starts[0] < TICK_GAP);
  const months = firstFits ? [0, ...starts] : starts;
  const clearOfMonths = (col: number) => months.every((m) => Math.abs(col - m) >= TICK_GAP);
  const mondays = weekly ? [] : dates.flatMap((d, col) => (d.getDay() === 1 && clearOfMonths(col) ? [col] : []));
  const ticks = [
    ...months.map((col) => ({ col, label: MONTHS[lang][dates[col].getMonth()] })),
    ...mondays.map((col) => ({ col, label: String(dates[col].getDate()) })),
  ];
  return ticks.sort((a, b) => a.col - b.col);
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
