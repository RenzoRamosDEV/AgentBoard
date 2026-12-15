import { describe, expect, it, vi } from "vitest";
import { DATA_CHANGED, INGEST_DONE, PANEL_SHOWN, SOURCES_STATUS, pauseWhileHidden, reflectVisibility, subscribeApp, subscribeTray, type Listen } from "../live";
import { readFileSync } from "node:fs";
import { createQueryStore } from "../query";

const source = (rel: string) => readFileSync(new URL(rel, import.meta.url), "utf8");
const trayPanelSource = source("../../tray/TrayWindow.tsx");

/** Bus de eventos de prueba con la forma de `listen` de Tauri. */
function fakeBus() {
  const handlers = new Map<string, Set<(e: { payload: unknown }) => void>>();
  const listen: Listen = (name, cb) => {
    const set = handlers.get(name) ?? new Set();
    set.add(cb as (e: { payload: unknown }) => void);
    handlers.set(name, set);
    return Promise.resolve(() => {
      set.delete(cb as (e: { payload: unknown }) => void);
    });
  };
  return {
    listen,
    emit: (name: string, payload: unknown = null) => handlers.get(name)?.forEach((h) => h({ payload })),
    listening: (name: string) => handlers.get(name)?.size ?? 0,
  };
}

const changed = { generation: 3, agents: ["claude-code"], days: [20260901] };

describe("suscripción de la ventana principal", () => {
  it("cada aviso cambia la generación de la caché y resalta solo tras el primer ingest://done", () => {
    const bus = fakeBus();
    const store = createQueryStore({ now: () => 0 });
    const h = { changed: vi.fn(), live: vi.fn() };
    subscribeApp(bus.listen, store, h);
    bus.emit(DATA_CHANGED, changed);
    expect(store.generation()).toBe(3);
    expect(h.changed).toHaveBeenCalledTimes(1);
    expect(h.live).not.toHaveBeenCalled();
    bus.emit(INGEST_DONE, { files: 1, lines: 1, records: 1, errors: 0, full: true });
    expect(store.generation()).toBe(4);
    expect(h.changed).toHaveBeenCalledTimes(2);
    expect(h.live).not.toHaveBeenCalled();
    bus.emit(DATA_CHANGED, { ...changed, generation: 4 });
    expect(store.generation()).toBe(5);
    expect(h.changed).toHaveBeenCalledTimes(3);
    expect(h.live).toHaveBeenCalledTimes(1);
  });

  it("un cambio en el estado de las fuentes vuelve a pedir solo ese estado, sin cambiar la generación", () => {
    const bus = fakeBus();
    const store = createQueryStore({ now: () => 0 });
    const sources = vi.fn(async () => ({ sources: [] }));
    const other = vi.fn(async () => 1);
    store.subscribe("sources_status|", sources, () => undefined);
    store.subscribe("get_summary|{}", other, () => undefined);
    const h = { changed: vi.fn(), live: vi.fn() };
    subscribeApp(bus.listen, store, h);
    bus.emit(SOURCES_STATUS, { sources: [] });
    expect(sources).toHaveBeenCalledTimes(2);
    expect(other).toHaveBeenCalledTimes(1);
    expect(store.generation()).toBe(0);
    expect(h.changed).not.toHaveBeenCalled();
  });

  it("deja de escuchar al soltarse", async () => {
    const bus = fakeBus();
    const off = subscribeApp(bus.listen, createQueryStore({ now: () => 0 }), { changed: vi.fn(), live: vi.fn() });
    expect(bus.listening(DATA_CHANGED)).toBe(1);
    off();
    await Promise.resolve();
    await Promise.resolve();
    expect(bus.listening(DATA_CHANGED)).toBe(0);
    expect(bus.listening(INGEST_DONE)).toBe(0);
  });
});

describe("suscripción del panel de la bandeja", () => {
  it("refresca con data:changed y al abrirse, no con ingest://done", () => {
    const bus = fakeBus();
    const bump = vi.fn();
    subscribeTray(bus.listen, bump);
    bus.emit(INGEST_DONE, {});
    expect(bump).not.toHaveBeenCalled();
    bus.emit(DATA_CHANGED, changed);
    bus.emit(PANEL_SHOWN);
    expect(bump).toHaveBeenCalledTimes(2);
  });

  it("el panel no programa intervalos ni escucha ingest://done", () => {
    expect(trayPanelSource).not.toMatch(/setInterval/);
    expect(trayPanelSource).not.toMatch(/ingest:\/\/done/);
  });
});

/** Doble de `document` con el elemento raíz y los oyentes de `visibilitychange`. */
function fakeVisibilityDoc(visibilityState: "visible" | "hidden") {
  const attrs = new Set<string>();
  const listeners = new Set<() => void>();
  return {
    visibilityState: visibilityState as string,
    documentElement: { toggleAttribute: (name: string, force: boolean) => (force ? attrs.add(name) : attrs.delete(name), force) },
    addEventListener: (type: string, cb: () => void) => type === "visibilitychange" && listeners.add(cb),
    removeEventListener: (type: string, cb: () => void) => type === "visibilitychange" && listeners.delete(cb),
    attrs,
    listeners,
    set(state: "visible" | "hidden") {
      this.visibilityState = state;
      listeners.forEach((cb) => cb());
    },
  };
}

describe("reflectVisibility", () => {
  it.each([
    ["visible", false],
    ["hidden", true],
  ] as const)("al instalarse con el documento %s, data-hidden = %s", (state, hidden) => {
    const doc = fakeVisibilityDoc(state);
    reflectVisibility(doc);
    expect(doc.attrs.has("data-hidden")).toBe(hidden);
  });

  it("marca y desmarca data-hidden con cada visibilitychange", () => {
    const doc = fakeVisibilityDoc("visible");
    reflectVisibility(doc);
    doc.set("hidden");
    expect([...doc.attrs]).toEqual(["data-hidden"]);
    doc.set("visible");
    expect([...doc.attrs]).toEqual([]);
  });

  it("la baja quita el oyente y deja de reflejar cambios", () => {
    const doc = fakeVisibilityDoc("visible");
    const off = reflectVisibility(doc);
    off();
    expect(doc.listeners.size).toBe(0);
    doc.set("hidden");
    expect(doc.attrs.size).toBe(0);
  });

  it("se instala al arrancar la interfaz", () => {
    expect(source("../../main.tsx")).toMatch(/reflectVisibility\(document\)/);
  });
});

describe("ventana oculta", () => {
  it("pauseWhileHidden sigue la visibilidad del documento en la caché de consultas", () => {
    const doc = fakeVisibilityDoc("hidden");
    const setHidden = vi.fn();
    const off = pauseWhileHidden(doc, { setHidden });
    expect(setHidden).toHaveBeenLastCalledWith(true);
    doc.set("visible");
    expect(setHidden).toHaveBeenLastCalledWith(false);
    doc.set("hidden");
    expect(setHidden).toHaveBeenLastCalledWith(true);
    off();
    expect(doc.listeners.size).toBe(0);
  });

  it("oculta, la caché no pide nada con los avisos y al mostrarse pide una vez lo montado", async () => {
    const bus = fakeBus();
    const doc = fakeVisibilityDoc("visible");
    const store = createQueryStore({ now: () => 0 });
    const fetcher = vi.fn(async () => 1);
    store.subscribe("get_summary|{}", fetcher, () => undefined);
    await Promise.resolve();
    pauseWhileHidden(doc, store);
    subscribeApp(bus.listen, store, { changed: vi.fn(), live: vi.fn() }, doc);
    doc.set("hidden");
    for (let g = 4; g < 9; g++) bus.emit(DATA_CHANGED, { ...changed, generation: g });
    expect(fetcher).toHaveBeenCalledTimes(1);
    doc.set("visible");
    expect(fetcher).toHaveBeenCalledTimes(2);
  });

  it("oculta, la ventana principal no repinta con cada aviso: una sola vez al volver a ser visible", () => {
    const bus = fakeBus();
    const doc = fakeVisibilityDoc("visible");
    const store = createQueryStore({ now: () => 0 });
    const h = { changed: vi.fn(), live: vi.fn() };
    subscribeApp(bus.listen, store, h, doc);
    doc.set("hidden");
    bus.emit(DATA_CHANGED, changed);
    bus.emit(INGEST_DONE, {});
    bus.emit(DATA_CHANGED, { ...changed, generation: 9 });
    expect(h.changed).not.toHaveBeenCalled();
    expect(h.live).not.toHaveBeenCalled();
    expect(store.generation()).toBe(9);
    doc.set("visible");
    expect(h.changed).toHaveBeenCalledTimes(1);
    doc.set("hidden");
    doc.set("visible");
    expect(h.changed).toHaveBeenCalledTimes(1);
    bus.emit(DATA_CHANGED, { ...changed, generation: 10 });
    expect(h.changed).toHaveBeenCalledTimes(2);
    expect(h.live).toHaveBeenCalledTimes(1);
  });

  it("la ventana principal deja de mirar la visibilidad al soltarse", () => {
    const doc = fakeVisibilityDoc("visible");
    const off = subscribeApp(fakeBus().listen, createQueryStore({ now: () => 0 }), { changed: vi.fn(), live: vi.fn() }, doc);
    expect(doc.listeners.size).toBe(1);
    off();
    expect(doc.listeners.size).toBe(0);
  });

  it("el panel oculto ignora data:changed y se refresca al abrirse", () => {
    const bus = fakeBus();
    const doc = fakeVisibilityDoc("hidden");
    const bump = vi.fn();
    subscribeTray(bus.listen, bump, doc);
    bus.emit(DATA_CHANGED, changed);
    bus.emit(DATA_CHANGED, changed);
    expect(bump).not.toHaveBeenCalled();
    doc.set("visible");
    bus.emit(PANEL_SHOWN);
    expect(bump).toHaveBeenCalledTimes(1);
    bus.emit(DATA_CHANGED, changed);
    expect(bump).toHaveBeenCalledTimes(2);
  });

  it("la interfaz pausa la caché de consultas con la ventana oculta al arrancar", () => {
    expect(source("../../main.tsx")).toMatch(/pauseWhileHidden\(document, queryStore\)/);
  });

  it("un visibilitychange que sigue oculto no repinta la ventana principal", () => {
    const bus = fakeBus();
    const doc = fakeVisibilityDoc("hidden");
    const h = { changed: vi.fn(), live: vi.fn() };
    subscribeApp(bus.listen, createQueryStore({ now: () => 0 }), h, doc);
    bus.emit(DATA_CHANGED, changed);
    doc.set("hidden");
    expect(h.changed).not.toHaveBeenCalled();
  });
});
