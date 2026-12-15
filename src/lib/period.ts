/** Periodos del filtro, calculados en hora local. */
export type PresetKind = "today" | "7d" | "30d" | "60d" | "90d" | "all";
export type PeriodKind = PresetKind | "custom";

/** Un periodo predefinido o un rango personalizado `[from, to)` en epoch ms. */
export type Period = { kind: PresetKind } | { kind: "custom"; from: number; to: number };

export const PERIODS: { kind: PresetKind; label: string; days?: number }[] = [
  { kind: "today", label: "Hoy", days: 1 },
  { kind: "7d", label: "7 días", days: 7 },
  { kind: "30d", label: "30 días", days: 30 },
  { kind: "60d", label: "60 días", days: 60 },
  { kind: "90d", label: "90 días", days: 90 },
  { kind: "all", label: "Todo" },
];

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
/** Rango `[from, to)` en epoch ms: los últimos N días incluido hoy; `undefined` = sin límite. */
export function periodRange(p: Period, now = new Date()): { from?: number; to?: number } {
  if (p.kind === "custom") return { from: p.from, to: p.to };
  const days = PERIODS.find((x) => x.kind === p.kind)?.days;
  if (!days) return {};
  return { from: addDays(startOfDay(now), -(days - 1)).getTime() };
}

export const monthStart = (now = new Date()) => new Date(now.getFullYear(), now.getMonth(), 1);
export const daysInMonth = (now = new Date()) => new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();

/** Proyección lineal a fin de mes: acumulado / días transcurridos × días del mes. */
export function projectMonth(spent: number, now = new Date()): number {
  const elapsed = now.getDate();
  return (spent / elapsed) * daysInMonth(now);
}

/**
 * Periodo inmediatamente anterior, de la misma duración: los N días que terminan justo antes
 * de que empiece el actual. `null` para «Todo», que no tiene anterior.
 */
export function previousRange(p: Period, now = new Date()): { from: number; to: number } | null {
  const days = PERIODS.find((x) => x.kind === p.kind)?.days;
  if (!days) return null;
  const start = addDays(startOfDay(now), -(days - 1));
  return { from: addDays(start, -days).getTime(), to: start.getTime() };
}

const parseDay = (s: string): Date | null => {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return d.getMonth() === Number(m[2]) - 1 && d.getDate() === Number(m[3]) ? d : null;
};

/** Rango personalizado de los días `AAAA-MM-DD` Desde y Hasta, ambos incluidos; `null` si falta uno o Desde > Hasta. */
export function customRange(from: string, to: string): Extract<Period, { kind: "custom" }> | null {
  const a = parseDay(from);
  const b = parseDay(to);
  if (!a || !b || a > b) return null;
  return { kind: "custom", from: a.getTime(), to: addDays(b, 1).getTime() };
}

/** El periodo es válido (al leerlo de un almacenamiento). */
export function isPeriod(x: unknown): x is Period {
  if (!x || typeof x !== "object") return false;
  const p = x as { kind?: unknown; from?: unknown; to?: unknown };
  if (p.kind === "custom") return typeof p.from === "number" && typeof p.to === "number" && p.from < p.to;
  return PERIODS.some((d) => d.kind === p.kind);
}
