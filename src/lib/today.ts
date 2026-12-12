/** Lo de hoy, sea cual sea el periodo: rangos del día local y la última sesión usada. */
import type { SessionRow } from "./api";

/** Una sesión cuenta como activa si tuvo llamadas en los últimos 15 minutos. */
export const ACTIVE_MS = 15 * 60_000;
const DAY_MS = 864e5;

/** Inicio del día local de `now` y de ayer, y el mismo instante de ayer (para comparar). */
export function todayRanges(now: number) {
  const d = new Date(now);
  const today = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const yesterday = new Date(d.getFullYear(), d.getMonth(), d.getDate() - 1).getTime();
  return { today, yesterday, sameTimeYesterday: now - DAY_MS };
}

/** La última sesión que se usó: la de datos más recientes, y si sigue activa (últimos 15 min). */
export function lastUsedSession(rows: SessionRow[], now: number): { session: SessionRow; active: boolean } | null {
  const last = rows.reduce<SessionRow | null>((a, b) => (!a || b.endedAt > a.endedAt ? b : a), null);
  return last ? { session: last, active: now - last.endedAt < ACTIVE_MS } : null;
}
