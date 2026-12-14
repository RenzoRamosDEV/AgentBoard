import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { accentSet } from "../accent";
import { RAINBOW, RAINBOW_CYCLE_MS, rainbowHex, type RainbowEnv } from "../rainbow";
import { ACCENT_KEY, applyAccent, initialAccent } from "../theme";

/** Raíz y almacenamiento falsos, en memoria. */
const fakeRoot = () => {
  const props = new Map<string, string>();
  return { props, style: { setProperty: (k: string, v: string) => void props.set(k, v) } };
};
const fakeStorage = (init: Record<string, string> = {}) => {
  const m = new Map(Object.entries(init));
  return { m, getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};

describe("applyAccent", () => {
  it("escribe el acento ajustado y su tinta, y guarda el elegido", () => {
    const root = fakeRoot();
    const storage = fakeStorage();
    const set = applyAccent("#3b4bd8", root, storage);
    expect(root.props.get("--accent")).toBe(set.accent);
    expect(set.accent).not.toBe("#3b4bd8");
    expect(root.props.get("--accent-ink")).toBe("#0f0f10");
    expect(storage.m.get(ACCENT_KEY)).toBe("#3b4bd8");
  });

  it("sin almacenamiento solo pinta", () => {
    const root = fakeRoot();
    applyAccent("#57c785", root, null);
    expect(root.props.get("--accent")).toBe("#57c785");
  });

  it("un almacenamiento que falla no impide pintar", () => {
    const root = fakeRoot();
    const broken = { getItem: () => null, setItem: () => { throw new Error("lleno"); } };
    applyAccent("#57c785", root, broken);
    expect(root.props.get("--accent")).toBe("#57c785");
  });
});

describe("applyAccent en modo arcoíris", () => {
  const env = (): RainbowEnv => ({
    now: () => Date.now(),
    every: (ms, fn) => {
      const id = setInterval(fn, ms);
      return () => clearInterval(id);
    },
    hidden: () => false,
    onVisibility: () => () => undefined,
    onReducedMotion: () => () => undefined,
    reducedMotion: () => false,
  });
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
  });
  afterEach(() => {
    applyAccent("#57c785", fakeRoot(), null);
    vi.useRealTimers();
  });

  it("pinta el tono de la hora ajustado a AA, guarda «rainbow» y lo va recorriendo", () => {
    const root = fakeRoot();
    const storage = fakeStorage();
    const set = applyAccent(RAINBOW, root, storage, env());
    expect(set.raw).toBe(RAINBOW);
    expect(root.props.get("--accent")).toBe(accentSet(rainbowHex(0)).accent);
    expect(root.props.get("--accent-ink")).toBe(accentSet(rainbowHex(0)).ink);
    expect(storage.m.get(ACCENT_KEY)).toBe(RAINBOW);
    vi.advanceTimersByTime(RAINBOW_CYCLE_MS / 3);
    expect(root.props.get("--accent")).toBe(accentSet(rainbowHex(RAINBOW_CYCLE_MS / 3)).accent);
  });

  it("elegir otro color deja el modo arcoíris", () => {
    const root = fakeRoot();
    applyAccent(RAINBOW, root, null, env());
    applyAccent("#57c785", root, null);
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(60_000);
    expect(root.props.get("--accent")).toBe("#57c785");
  });

  it("volver a aplicarlo no acumula temporizadores", () => {
    applyAccent(RAINBOW, fakeRoot(), null, env());
    applyAccent(RAINBOW, fakeRoot(), null, env());
    expect(vi.getTimerCount()).toBe(1);
  });
});

describe("initialAccent", () => {
  it("el último acento guardado en el equipo", () => expect(initialAccent(fakeStorage({ [ACCENT_KEY]: "#57c785" }))).toBe("#57c785"));
  it("también el modo arcoíris", () => expect(initialAccent(fakeStorage({ [ACCENT_KEY]: RAINBOW }))).toBe(RAINBOW));
  it("sin valor o con uno inválido, el de por defecto", () => {
    expect(initialAccent(fakeStorage())).toBe("#f2a33a");
    expect(initialAccent(fakeStorage({ [ACCENT_KEY]: "verde" }))).toBe("#f2a33a");
    expect(initialAccent(null)).toBe("#f2a33a");
  });
});
