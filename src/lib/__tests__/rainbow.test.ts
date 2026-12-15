// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { accentSet, contrast, DEFAULT_ACCENT, parseHex } from "../accent";
import { browserRainbowEnv, hueAt, isRainbow, RAINBOW, RAINBOW_CYCLE_MS, RAINBOW_TICK_MS, rainbowHex, startRainbow, type RainbowEnv } from "../rainbow";

/** Entorno falso: reloj y temporizadores de vitest, visibilidad y movimiento reducido a mano. */
const fakeEnv = (opts: { hidden?: boolean; reducedMotion?: boolean } = {}) => {
  let hidden = opts.hidden ?? false;
  let reduced = opts.reducedMotion ?? false;
  const listeners = new Set<() => void>();
  const motionListeners = new Set<() => void>();
  const env: RainbowEnv = {
    now: () => Date.now(),
    every: (ms, fn) => {
      const id = setInterval(fn, ms);
      return () => clearInterval(id);
    },
    hidden: () => hidden,
    onVisibility: (fn) => {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    reducedMotion: () => reduced,
    onReducedMotion: (fn) => {
      motionListeners.add(fn);
      return () => motionListeners.delete(fn);
    },
  };
  const setHidden = (h: boolean) => {
    hidden = h;
    listeners.forEach((l) => l());
  };
  const setReducedMotion = (r: boolean) => {
    reduced = r;
    motionListeners.forEach((l) => l());
  };
  return { env, setHidden, setReducedMotion, listeners, motionListeners };
};

describe("hueAt", () => {
  it.each([
    [0, 0],
    [RAINBOW_CYCLE_MS / 4, 90],
    [RAINBOW_CYCLE_MS / 2, 180],
    [RAINBOW_CYCLE_MS - 500, 359],
    [RAINBOW_CYCLE_MS, 0],
    [RAINBOW_CYCLE_MS * 7 + RAINBOW_CYCLE_MS / 2, 180],
  ])("hueAt(%i) = %i°", (now, hue) => expect(hueAt(now)).toBeCloseTo(hue, 6));

  it("un ciclo dura 3 minutos y avanza ~2° por segundo", () => {
    expect(RAINBOW_CYCLE_MS).toBe(180_000);
    expect(RAINBOW_TICK_MS).toBe(1000);
    expect(hueAt(RAINBOW_TICK_MS) - hueAt(0)).toBeCloseTo(2, 6);
  });
});

describe("rainbowHex", () => {
  it("en 34° es casi el acento por defecto (misma saturación y luminosidad)", () => {
    const at34 = (34 / 360) * RAINBOW_CYCLE_MS;
    expect(rainbowHex(at34)).toBe("#f2a23a");
  });

  it.each([
    [0, "#f23a3a"],
    [60, "#f2f23a"],
    [120, "#3af23a"],
    [180, "#3af2f2"],
    [240, "#3a3af2"],
    [300, "#f23af2"],
    [90, "#96f23a"],
    [10, "#f2593a"],
  ])("en %i° da %s", (deg, hex) => expect(rainbowHex((deg / 360) * RAINBOW_CYCLE_MS)).toBe(hex));

  it("siempre es un HEX válido y, ajustado, llega a AA sobre el fondo", () => {
    for (let deg = 0; deg < 360; deg += 15) {
      const hex = rainbowHex((deg / 360) * RAINBOW_CYCLE_MS);
      expect(parseHex(hex)).toBe(hex);
      expect(contrast(accentSet(hex).accent, "#0f0f10")).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("es función solo de la hora: dos ventanas a la vez dan el mismo color", () => expect(rainbowHex(123_456_789)).toBe(rainbowHex(123_456_789)));
});

describe("isRainbow", () => {
  it.each([
    ["rainbow", true],
    ["Rainbow", false],
    [" rainbow", false],
    ["#f2a33a", false],
    ["", false],
  ])("isRainbow(%j) = %s", (v, expected) => expect(isRainbow(v)).toBe(expected));
  it("el valor guardado es «rainbow»", () => expect(RAINBOW).toBe("rainbow"));
});

describe("startRainbow", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
  });
  afterEach(() => vi.useRealTimers());

  it("pinta al momento y luego cada segundo según la hora", () => {
    const { env } = fakeEnv();
    const paint = vi.fn();
    startRainbow(paint, env);
    expect(paint).toHaveBeenCalledTimes(1);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(0));
    vi.advanceTimersByTime(999);
    expect(paint).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1);
    expect(paint).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(60_000);
    expect(paint).toHaveBeenCalledTimes(62);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(61_000));
  });

  it("parar cancela el temporizador y deja de escuchar la visibilidad", () => {
    const { env, listeners } = fakeEnv();
    const paint = vi.fn();
    const stop = startRainbow(paint, env);
    stop();
    vi.advanceTimersByTime(10_000);
    expect(paint).toHaveBeenCalledTimes(1);
    expect(listeners.size).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("con la ventana oculta no hay temporizador; al mostrarse repinta y reanuda", () => {
    const { env, setHidden } = fakeEnv();
    const paint = vi.fn();
    startRainbow(paint, env);
    setHidden(true);
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(30_000);
    expect(paint).toHaveBeenCalledTimes(1);
    setHidden(false);
    expect(paint).toHaveBeenCalledTimes(2);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(30_000));
    vi.advanceTimersByTime(1000);
    expect(paint).toHaveBeenCalledTimes(3);
  });

  it("mostrarse dos veces seguidas no duplica el temporizador", () => {
    const { env, setHidden } = fakeEnv();
    startRainbow(vi.fn(), env);
    setHidden(false);
    expect(vi.getTimerCount()).toBe(1);
  });

  it("si arranca oculta, pinta una vez y espera a mostrarse", () => {
    const { env, setHidden } = fakeEnv({ hidden: true });
    const paint = vi.fn();
    startRainbow(paint, env);
    expect(paint).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(0);
    setHidden(false);
    expect(vi.getTimerCount()).toBe(1);
  });

  it("parar también deja de escuchar el movimiento reducido", () => {
    const { env, motionListeners } = fakeEnv();
    startRainbow(vi.fn(), env)();
    expect(motionListeners.size).toBe(0);
  });

  it("con movimiento reducido pinta el acento por defecto, sea la hora que sea, y no programa nada", () => {
    for (const t of [0, RAINBOW_CYCLE_MS / 2, 129_540]) {
      vi.setSystemTime(t);
      const { env } = fakeEnv({ reducedMotion: true });
      const paint = vi.fn();
      const stop = startRainbow(paint, env);
      expect(paint).toHaveBeenCalledOnce();
      expect(paint).toHaveBeenCalledWith(DEFAULT_ACCENT);
      expect(vi.getTimerCount()).toBe(0);
      stop();
    }
  });

  it("activar el movimiento reducido en marcha detiene el ciclo y fija el acento por defecto", () => {
    const { env, setReducedMotion } = fakeEnv();
    const paint = vi.fn();
    startRainbow(paint, env);
    vi.advanceTimersByTime(5000);
    setReducedMotion(true);
    expect(vi.getTimerCount()).toBe(0);
    expect(paint).toHaveBeenLastCalledWith(DEFAULT_ACCENT);
    const calls = paint.mock.calls.length;
    vi.advanceTimersByTime(30_000);
    expect(paint).toHaveBeenCalledTimes(calls);
  });

  it("desactivarlo en marcha reanuda el ciclo desde la hora actual", () => {
    const { env, setReducedMotion } = fakeEnv({ reducedMotion: true });
    const paint = vi.fn();
    startRainbow(paint, env);
    vi.advanceTimersByTime(20_000);
    setReducedMotion(false);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(20_000));
    expect(vi.getTimerCount()).toBe(1);
    vi.advanceTimersByTime(1000);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(21_000));
  });

  it("desactivarlo con la ventana oculta no arranca el temporizador hasta que se vea", () => {
    const { env, setHidden, setReducedMotion } = fakeEnv({ reducedMotion: true, hidden: true });
    const paint = vi.fn();
    startRainbow(paint, env);
    expect(paint).toHaveBeenCalledOnce();
    expect(paint).toHaveBeenCalledWith(DEFAULT_ACCENT);
    setReducedMotion(false);
    expect(vi.getTimerCount()).toBe(0);
    setHidden(false);
    expect(vi.getTimerCount()).toBe(1);
  });

  it("con movimiento reducido, mostrarse u ocultarse no arranca el ciclo", () => {
    const { env, setHidden } = fakeEnv({ reducedMotion: true });
    const paint = vi.fn();
    startRainbow(paint, env);
    setHidden(true);
    setHidden(false);
    expect(vi.getTimerCount()).toBe(0);
    expect(paint).toHaveBeenLastCalledWith(DEFAULT_ACCENT);
  });
});

describe("browserRainbowEnv", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("lee la hora, la visibilidad del documento y avisa al cambiar", () => {
    const env = browserRainbowEnv();
    vi.setSystemTime(42_000);
    expect(env.now()).toBe(42_000);
    const spy = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    expect(env.hidden()).toBe(true);
    spy.mockReturnValue(false);
    expect(env.hidden()).toBe(false);
    const fn = vi.fn();
    const off = env.onVisibility(fn);
    document.dispatchEvent(new Event("visibilitychange"));
    expect(fn).toHaveBeenCalledOnce();
    off();
    document.dispatchEvent(new Event("visibilitychange"));
    expect(fn).toHaveBeenCalledOnce();
  });

  it("every repite y se cancela", () => {
    const fn = vi.fn();
    const cancel = browserRainbowEnv().every(500, fn);
    vi.advanceTimersByTime(1000);
    expect(fn).toHaveBeenCalledTimes(2);
    cancel();
    vi.advanceTimersByTime(1000);
    expect(fn).toHaveBeenCalledTimes(2);
  });

  it("movimiento reducido según la preferencia del sistema; sin matchMedia, no", () => {
    const query = vi.fn((q: string) => ({ matches: q === "(prefers-reduced-motion: reduce)" }));
    vi.stubGlobal("matchMedia", query);
    expect(browserRainbowEnv().reducedMotion()).toBe(true);
    vi.stubGlobal("matchMedia", () => ({ matches: false }));
    expect(browserRainbowEnv().reducedMotion()).toBe(false);
    vi.stubGlobal("matchMedia", undefined);
    expect(browserRainbowEnv().reducedMotion()).toBe(false);
  });

  it("avisa cuando cambia la preferencia de movimiento reducido y deja de escuchar", () => {
    const media = new EventTarget();
    const query = vi.fn(() => media);
    vi.stubGlobal("matchMedia", query);
    const fn = vi.fn();
    const off = browserRainbowEnv().onReducedMotion(fn);
    expect(query).toHaveBeenCalledWith("(prefers-reduced-motion: reduce)");
    media.dispatchEvent(new Event("change"));
    expect(fn).toHaveBeenCalledOnce();
    off();
    media.dispatchEvent(new Event("change"));
    expect(fn).toHaveBeenCalledOnce();
  });

  it("sin matchMedia, escuchar el movimiento reducido no falla", () => {
    vi.stubGlobal("matchMedia", undefined);
    const off = browserRainbowEnv().onReducedMotion(vi.fn());
    expect(() => off()).not.toThrow();
  });
});
