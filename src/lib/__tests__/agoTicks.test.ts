import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { vi } from "vitest";
import { agoParts, scheduleAgo } from "../ago";

const S = 1000;
const MIN = 60 * S;
const T0 = Date.UTC(2026, 11, 6, 12, 0, 0);

/** Doble de `document`: visibilidad conmutables y registro de oyentes de `visibilitychange`. */
function fakeDocument(visibilityState: "visible" | "hidden" = "visible") {
  const listeners = new Set<() => void>();
  return {
    visibilityState: visibilityState as string,
    addEventListener: (type: string, cb: () => void) => type === "visibilitychange" && listeners.add(cb),
    removeEventListener: (type: string, cb: () => void) => type === "visibilitychange" && listeners.delete(cb),
    listeners,
    set(state: "visible" | "hidden") {
      this.visibilityState = state;
      listeners.forEach((cb) => cb());
    },
  };
}

/** Texto que mostraría el componente en cada tic. */
const recorder = (ts: number) => {
  const shown: string[] = [];
  return { shown, tick: () => shown.push(JSON.stringify(agoParts(Date.now() - ts))) };
};

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(T0);
});
afterEach(() => vi.useRealTimers());

describe("scheduleAgo", () => {
  it("visible: hace un tic justo cuando cambia el texto y no antes", () => {
    const doc = fakeDocument();
    const r = recorder(T0 - 90 * S);
    scheduleAgo(doc, T0 - 90 * S, r.tick);
    vi.advanceTimersByTime(60 * S - 1);
    expect(r.shown).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(r.shown).toEqual([JSON.stringify({ unit: "min", n: 3 })]);
  });

  it("cada tic muestra un texto distinto del anterior: 62 tics en los 3 primeros minutos", () => {
    const doc = fakeDocument();
    const r = recorder(T0);
    scheduleAgo(doc, T0, r.tick);
    vi.advanceTimersByTime(3 * MIN);
    expect(r.shown).toHaveLength(59 + 3);
    expect(new Set(r.shown).size).toBe(r.shown.length);
    expect(r.shown.at(-1)).toBe(JSON.stringify({ unit: "min", n: 3 }));
  });

  it("oculto desde el principio: no programa nada", () => {
    const doc = fakeDocument("hidden");
    const r = recorder(T0);
    scheduleAgo(doc, T0, r.tick);
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(30 * S);
    expect(r.shown).toEqual([]);
  });

  it("al ocultarse cancela el tic pendiente y no vuelve a pintar", () => {
    const doc = fakeDocument();
    const r = recorder(T0);
    scheduleAgo(doc, T0, r.tick);
    doc.set("hidden");
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(30 * S);
    expect(r.shown).toEqual([]);
  });

  it("al volver a visible tras 5 min recalcula de inmediato y sigue al ritmo del texto", () => {
    const doc = fakeDocument();
    const r = recorder(T0);
    scheduleAgo(doc, T0, r.tick);
    doc.set("hidden");
    vi.advanceTimersByTime(5 * MIN);
    doc.set("visible");
    expect(r.shown).toEqual([JSON.stringify({ unit: "min", n: 5 })]);
    expect(vi.getTimerCount()).toBe(1);
    vi.advanceTimersByTime(30 * S - 1);
    expect(r.shown).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(r.shown.at(-1)).toBe(JSON.stringify({ unit: "min", n: 6 }));
  });

  it("un aviso repetido de visible no duplica temporizadores", () => {
    const doc = fakeDocument();
    scheduleAgo(doc, T0, () => {});
    doc.set("visible");
    doc.set("visible");
    expect(vi.getTimerCount()).toBe(1);
  });

  it("la baja quita el temporizador y el oyente", () => {
    const doc = fakeDocument();
    const r = recorder(T0);
    const off = scheduleAgo(doc, T0, r.tick);
    off();
    expect(vi.getTimerCount()).toBe(0);
    expect(doc.listeners.size).toBe(0);
    vi.advanceTimersByTime(MIN);
    expect(r.shown).toEqual([]);
  });
});
