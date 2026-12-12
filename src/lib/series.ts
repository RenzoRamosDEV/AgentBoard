/** Series temporales del backend convertidas en barras apiladas con cubos vacíos rellenos. */
import type { SeriesPoint } from "./api";
import type { StackedBar } from "../components/charts/index";

export type Bucket = "day" | "hour";

const startOf = (ts: number, b: Bucket) => {
  const d = new Date(ts);
  return b === "day" ? new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() : new Date(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours()).getTime();
};
const next = (ts: number, b: Bucket) => {
  const d = new Date(ts);
  return b === "day" ? new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime() : new Date(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours() + 1).getTime();
};

/** Inicio de cada día (u hora) local del rango; sin `from`, desde el primer dato; sin `to`, hasta `now`. */
export function buckets(range: { from?: number; to?: number }, b: Bucket, dataTs: number[], now: number): number[] {
  const first = range.from ?? (dataTs.length ? Math.min(...dataTs) : null);
  if (first === null) return [];
  const end = range.to ?? next(startOf(now, b), b);
  const out: number[] = [];
  for (let ts = startOf(first, b); ts < end; ts = next(ts, b)) out.push(ts);
  return out;
}

export interface StackOptions {
  order: (a: string, b: string) => number;
  color: (key: string, index: number) => string;
  label: (ts: number) => string;
  /** Tope de series; las de menos gasto se suman en `__rest`. */
  max?: number;
  restLabel?: string;
  restColor?: string;
}

export function stackSeries(points: SeriesPoint[], starts: number[], b: Bucket, o: StackOptions): StackedBar[] {
  const totals = new Map<string, { label: string; total: number }>();
  for (const p of points) {
    const e = totals.get(p.key) ?? { label: p.label, total: 0 };
    e.total += p.costUsd;
    totals.set(p.key, e);
  }
  const ranked = [...totals.keys()].sort((a, c) => totals.get(c)!.total - totals.get(a)!.total);
  const keep = o.max && ranked.length > o.max ? ranked.slice(0, o.max) : ranked;
  const kept = new Set(keep);
  const keys = [...keep].sort(o.order);
  const hasRest = keep.length < ranked.length;
  const index = new Map(starts.map((ts, i) => [ts, i]));
  const sums = starts.map(() => new Map<string, number>());
  for (const p of points) {
    const i = index.get(startOf(p.ts, b));
    if (i === undefined) continue;
    const k = kept.has(p.key) ? p.key : "__rest";
    sums[i].set(k, (sums[i].get(k) ?? 0) + p.costUsd);
  }
  return starts.map((ts, i) => ({
    key: String(ts),
    label: o.label(ts),
    segments: [
      ...keys.map((k, j) => ({ key: k, label: totals.get(k)!.label, color: o.color(k, j), value: sums[i].get(k) ?? 0 })),
      ...(hasRest ? [{ key: "__rest", label: o.restLabel ?? "", color: o.restColor ?? "", value: sums[i].get("__rest") ?? 0 }] : []),
    ],
  }));
}
