export const SCROLLING_ATTR = "data-scrolling";

interface Activity {
  /** Momento del último evento de desplazamiento. */
  last: number;
  timer: ReturnType<typeof setTimeout>;
}

/**
 * Marca con `data-scrolling` el elemento que se está desplazando (la raíz si es la ventana) y quita la marca
 * tras `ms` sin desplazarse; el CSS solo pinta la barra con la marca. Devuelve la función que deja de escuchar.
 *
 * El desplazamiento llega decenas de veces por segundo: cada evento solo apunta la hora. La marca se pone
 * una vez y un único temporizador por elemento comprueba al vencer si hubo desplazamiento después; si lo
 * hubo, espera lo que falta desde el último.
 */
export function trackScrollActivity(doc: Document, ms = 800, now: () => number = () => Date.now()): () => void {
  const active = new Map<Element, Activity>();
  const clear = (el: Element) => {
    el.removeAttribute(SCROLLING_ATTR);
    active.delete(el);
  };
  const check = (el: Element) => {
    const a = active.get(el);
    if (!a) return;
    const idle = now() - a.last;
    if (idle >= ms) clear(el);
    else a.timer = setTimeout(() => check(el), ms - idle);
  };
  const onScroll = (e: Event) => {
    const el = e.target instanceof Element ? e.target : doc.documentElement;
    const a = active.get(el);
    if (a) {
      a.last = now();
      return;
    }
    if (!el.hasAttribute(SCROLLING_ATTR)) el.setAttribute(SCROLLING_ATTR, "");
    active.set(el, { last: now(), timer: setTimeout(() => check(el), ms) });
  };
  // `scroll` no burbujea: en captura llegan también los de los elementos internos.
  doc.addEventListener("scroll", onScroll, { capture: true, passive: true });
  return () => {
    doc.removeEventListener("scroll", onScroll, { capture: true });
    for (const [el, a] of active) {
      clearTimeout(a.timer);
      clear(el);
    }
  };
}
