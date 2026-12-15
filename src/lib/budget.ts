/** Estado del presupuesto del mes: proporción gastada, aviso al 80 %, exceso y proyección. */
import { projectMonth } from "./period";

const NEAR = 0.8;

export function budgetStatus(spent: number, limit: number, now = new Date()) {
  const pct = limit > 0 ? spent / limit : 0;
  return { pct, near: pct >= NEAR, over: spent > limit, exceed: Math.max(0, spent - limit), projected: projectMonth(spent, now) };
}
