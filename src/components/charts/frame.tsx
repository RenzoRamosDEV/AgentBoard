import { useLayoutEffect, useRef, useState, type RefObject } from "react";

/** Ancho del contenedor (se vuelve a medir al redimensionar); 800 hasta la primera medida. */
export function useWidth<T extends HTMLElement>(fallback = 800): [RefObject<T | null>, number] {
  const ref = useRef<T>(null);
  const [width, setWidth] = useState(fallback);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(([entry]) => {
      const w = Math.round(entry.contentRect.width);
      if (w > 0) setWidth(w);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, width];
}

/** Margen izquierdo del eje Y en los gráficos con eje. */
export const AXIS_LEFT = 44;
export const AXIS_BOTTOM = 22;

/** Rectángulo con las esquinas superiores redondeadas (barras). */
export function topRoundedPath(x: number, y: number, w: number, h: number, r: number): string {
  const rr = Math.max(0, Math.min(r, w / 2, h));
  return `M${x},${y + h}V${y + rr}Q${x},${y} ${x + rr},${y}H${x + w - rr}Q${x + w},${y} ${x + w},${y + rr}V${y + h}Z`;
}

/** Hasta `max` posiciones repartidas para las etiquetas del eje X. */
export function labelIndexes(n: number, max = 8): number[] {
  if (n <= max) return Array.from({ length: n }, (_, i) => i);
  const step = Math.ceil(n / max);
  return Array.from({ length: n }, (_, i) => i).filter((i) => i % step === 0);
}
