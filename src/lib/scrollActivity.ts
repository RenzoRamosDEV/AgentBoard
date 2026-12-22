export const SCROLLING_ATTR = "data-scrolling";

/**
 * Marca con `data-scrolling` el elemento que se está desplazando (la raíz si es la ventana) y quita la marca
 * tras `ms` sin desplazarse; el CSS solo pinta la barra con la marca. Devuelve la función que deja de escuchar.
 */
export function trackScrollActivity(doc: Document, ms = 800): () => void {
  const timers = new Map<Element, ReturnType<typeof setTimeout>>();
  const clear = (el: Element) => {
    el.removeAttribute(SCROLLING_ATTR);
    timers.delete(el);
  };
  const onScroll = (e: Event) => {
    const el = e.target instanceof Element ? e.target : doc.documentElement;
    clearTimeout(timers.get(el));
    el.setAttribute(SCROLLING_ATTR, "");
    timers.set(el, setTimeout(() => clear(el), ms));
  };
  // `scroll` no burbujea: en captura llegan también los de los elementos internos.
  doc.addEventListener("scroll", onScroll, { capture: true, passive: true });
  return () => {
    doc.removeEventListener("scroll", onScroll, { capture: true });
    for (const [el, timer] of timers) {
      clearTimeout(timer);
      clear(el);
    }
  };
}
