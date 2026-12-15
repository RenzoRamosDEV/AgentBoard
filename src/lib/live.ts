/** Avisos del backend que refrescan las vistas. */
import type { DataChanged } from "./api";
import type { QueryStore } from "./query";

/** Cambiaron datos confirmados (como mucho uno por segundo). */
export const DATA_CHANGED = "data:changed";
/** Terminó el escaneo inicial o el de una reconstrucción de la caché. */
export const INGEST_DONE = "ingest://done";
/** Cambió el estado de las fuentes (tras cada escaneo completo o un cambio del vigilante). */
export const SOURCES_STATUS = "sources://status";
/** Consulta del estado de las fuentes en la caché de consultas (comando y clave vacía). */
const SOURCES_QUERY = "sources_status|";
/** Se abrió el panel de la bandeja. */
export const PANEL_SHOWN = "panel://shown";

/** La forma de `listen` de Tauri que usan las suscripciones (inyectable en los tests). */
export type Listen = <T>(event: string, cb: (e: { payload: T }) => void) => Promise<() => void>;

const releaseAll = (offs: Promise<() => void>[]) => () => {
  for (const off of offs) void off.then((f) => f());
};

/** Lo que miran las suscripciones de la visibilidad del documento (inyectable en los tests). */
export type VisibilitySource = Pick<VisibilityRoot, "visibilityState" | "addEventListener" | "removeEventListener">;

const currentDocument = (): VisibilitySource | undefined => (typeof document === "undefined" ? undefined : document);
const isHidden = (doc: VisibilitySource | undefined) => doc?.visibilityState === "hidden";

/**
 * Ventana principal: cada aviso de datos cambia la generación de la caché de consultas (que
 * vuelve a pedir solo lo montado); el indicador en vivo se resalta solo con los avisos que llegan
 * tras el primer `ingest://done` (los del escaneo inicial no son «en vivo»). Con la ventana oculta
 * no se repinta con cada aviso: `changed` se llama una sola vez al volver a ser visible.
 */
export function subscribeApp(
  listen: Listen,
  store: Pick<QueryStore, "generation" | "setGeneration" | "invalidate">,
  h: { changed: () => void; live: () => void },
  doc: VisibilitySource | undefined = currentDocument(),
): () => void {
  let initialDone = false;
  let missed = false;
  const changed = () => {
    if (isHidden(doc)) missed = true;
    else h.changed();
  };
  const onVisibility = () => {
    if (isHidden(doc) || !missed) return;
    missed = false;
    h.changed();
  };
  doc?.addEventListener("visibilitychange", onVisibility);
  const release = releaseAll([
    listen(INGEST_DONE, () => {
      initialDone = true;
      store.setGeneration(store.generation() + 1);
      changed();
    }),
    listen<DataChanged>(DATA_CHANGED, (e) => {
      store.setGeneration(e.payload.generation);
      changed();
      if (initialDone && !isHidden(doc)) h.live();
    }),
    listen(SOURCES_STATUS, () => store.invalidate(SOURCES_QUERY)),
  ]);
  return () => {
    doc?.removeEventListener("visibilitychange", onVisibility);
    release();
  };
}

/**
 * Panel de la bandeja: refresca con cada aviso de datos y al abrirse; sin intervalos. Oculto
 * ignora los avisos de datos: al abrirse (`panel://shown`) ya se refresca.
 */
export function subscribeTray(listen: Listen, bump: () => void, doc: VisibilitySource | undefined = currentDocument()): () => void {
  return releaseAll([
    listen<DataChanged>(DATA_CHANGED, () => {
      if (!isHidden(doc)) bump();
    }),
    listen(PANEL_SHOWN, bump),
  ]);
}

/** La caché de consultas deja de pedir datos mientras el documento está oculto (ver `QueryStore.setHidden`). */
export function pauseWhileHidden(doc: VisibilitySource, store: Pick<QueryStore, "setHidden">): () => void {
  const sync = () => store.setHidden(isHidden(doc));
  sync();
  doc.addEventListener("visibilitychange", sync);
  return () => doc.removeEventListener("visibilitychange", sync);
}

/** Lo que usa `reflectVisibility` de `document` (inyectable en los tests). */
export interface VisibilityRoot {
  visibilityState: string;
  documentElement: { toggleAttribute(name: string, force: boolean): boolean };
  addEventListener(type: "visibilitychange", cb: () => void): void;
  removeEventListener(type: "visibilitychange", cb: () => void): void;
}

/** Pone `data-hidden` en la raíz mientras el documento está oculto (el CSS pausa así las animaciones). */
export function reflectVisibility(doc: VisibilityRoot): () => void {
  const sync = () => doc.documentElement.toggleAttribute("data-hidden", doc.visibilityState === "hidden");
  sync();
  doc.addEventListener("visibilitychange", sync);
  return () => doc.removeEventListener("visibilitychange", sync);
}
