/** Escalas y geometría de los gráficos SVG, sin DOM. */

/** Pasos «redondos» del eje (× 10ⁿ). */
const STEPS = [1, 2, 5];
/** Como mucho, tramos del eje. */
const MAX_INTERVALS = 5;

/**
 * Escala del eje para valores hasta `v`: el menor paso redondo (1, 2 o 5 × 10ⁿ; con
 * `integer`, solo enteros) con el que caben en 5 tramos, el máximo como múltiplo del paso y las
 * marcas de 0 a ese máximo. Así se ven `$0 · $5 · $10 · $15` y no `$3.75` o `$11.25`, y en
 * ejes de conteo `0 · 1 · 2 · 3`, sin decimales que redondeados repitan o salten números.
 *
 * Con `intervals` el eje tiene exactamente esos tramos (al menos uno), con el menor paso redondo
 * que llega a `v`: un segundo eje comparte así la cuadrícula del primero.
 */
export function axisScale(v: number, { integer = false, intervals: fixed }: { integer?: boolean; intervals?: number } = {}): { max: number; ticks: number[] } {
  const value = v > 0 ? v : 1;
  const round = (x: number) => Number(x.toFixed(10));
  const scale = (step: number, intervals: number) => ({ max: round(step * intervals), ticks: Array.from({ length: intervals + 1 }, (_, i) => round(step * i)) });
  const fits = (s: number, intervals: number) => Math.ceil(value / s - 1e-9) <= intervals;
  const roundSteps = (intervals: number) => {
    const mag = 10 ** Math.floor(Math.log10(value / intervals));
    return [mag, mag * 10].flatMap((m) => STEPS.map((s) => s * m));
  };
  if (fixed !== undefined) {
    const intervals = fixed >= 1 ? Math.floor(fixed) : 1;
    return scale(roundSteps(intervals).find((s) => fits(s, intervals))!, intervals);
  }
  const step =
    roundSteps(MAX_INTERVALS).find((s) => (!integer || (s >= 1 && Number.isInteger(s))) && fits(s, MAX_INTERVALS)) ??
    (integer ? Math.max(1, Math.ceil(value / MAX_INTERVALS)) : value / MAX_INTERVALS);
  return scale(step, Math.max(1, Math.ceil(value / step - 1e-9)));
}

/** Separación entre barras según cuántas hay. */
export const barGap = (n: number) => (n <= 40 ? 3 : n <= 100 ? 2 : 1);

/** Ancho máximo de una barra: con pocos días no se estira por todo el gráfico. */
const MAX_BAR = 28;

/** Barra dentro de su hueco: el hueco menos la separación, como mucho `MAX_BAR` y centrada. */
export function slotBar(slot: number, gap: number): { offset: number; width: number } {
  const width = Math.max(1, Math.min(MAX_BAR, slot - gap));
  return { offset: (slot - width) / 2, width };
}

/** Nivel 0–4 del mapa de calor según la fracción del máximo. */
export function heatLevel(v: number, max: number): number {
  if (!(v > 0) || !(max > 0)) return 0;
  const f = v / max;
  return f < 0.2 ? 1 : f < 0.45 ? 2 : f < 0.7 ? 3 : 4;
}

/** Nivel 0–4 del calendario de contribuciones. */
export const contribLevel = (n: number) => (n <= 0 ? 0 : n <= 3 ? 1 : n <= 6 ? 2 : n <= 10 ? 3 : 4);

/** Media móvil de hasta 7 valores terminando en cada posición. */
export function movingAverage7(values: number[]): number[] {
  return values.map((_, i) => {
    const win = values.slice(Math.max(0, i - 6), i + 1);
    return win.reduce((a, b) => a + b, 0) / win.length;
  });
}

/** Los `n` de más valor y, si sobran, una fila `__rest` con la suma de los demás. */
export function topAndRest<T extends { key: string; label: string; value: number }>(items: T[], n: number, restLabel: string): { key: string; label: string; value: number }[] {
  const sorted = [...items].sort((a, b) => b.value - a.value);
  const top = sorted.slice(0, n).map(({ key, label, value }) => ({ key, label, value }));
  const rest = sorted.slice(n);
  return rest.length ? [...top, { key: "__rest", label: restLabel, value: rest.reduce((a, x) => a + x.value, 0) }] : top;
}

/** Línea y área de un minigráfico de `w`×`h`: el máximo a 4 px del borde superior y el cero a 2 px del inferior. */
export function sparkPaths(values: number[], w: number, h: number): { line: string; area: string } {
  if (!values.length) return { line: "", area: "" };
  const max = Math.max(...values) || 1;
  const n = values.length;
  const pts = values.map((v, i) => `${(n === 1 ? w / 2 : (i / (n - 1)) * w).toFixed(1)},${(h - 2 - (v / max) * (h - 6)).toFixed(1)}`);
  return { line: `M${pts.join("L")}`, area: `M0,${h}L${pts.join("L")}L${w},${h}Z` };
}

/** Ancho CSS de `part` sobre `whole` con un decimal; 0% si no hay total. */
export const barWidth = (part: number, whole: number) => `${whole > 0 ? Math.round((part / whole) * 1000) / 10 : 0}%`;

/** La mayor suma de todas las series en un mismo punto (techo de un apilado); 0 sin datos. */
export const stackedMax = (series: number[][]): number => Math.max(0, ...(series[0] ?? []).map((_, i) => series.reduce((a, s) => a + s[i], 0)));

/**
 * Área y línea superior de cada banda de un apilado de `w`×`h` con techo `max`, en el orden dado
 * (la primera, abajo). Con un solo punto la banda es plana de lado a lado.
 */
export function stackedAreaPaths(series: number[][], w: number, h: number, max: number): { line: string; area: string }[] {
  const scale = max > 0 ? max : 1;
  const n = series[0]?.length ?? 0;
  const xs = n === 1 ? [0, w] : Array.from({ length: n }, (_, i) => (i / (n - 1)) * w);
  const at = (values: number[], i: number) => values[n === 1 ? 0 : i];
  let base = xs.map(() => 0);
  return series.map((s) => {
    const top = base.map((b, i) => b + at(s, i));
    const pts = (ys: number[]) => xs.map((x, i) => `${x.toFixed(1)},${(h - (ys[i] / scale) * h).toFixed(1)}`);
    const upper = pts(top);
    const lower = pts(base).reverse();
    base = top;
    return { line: `M${upper.join("L")}`, area: `M${upper.join("L")}L${lower.join("L")}Z` };
  });
}
