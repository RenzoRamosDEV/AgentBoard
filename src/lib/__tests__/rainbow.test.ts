// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { accentSet, contrast, parseHex } from "../accent";
import { browserRainbowEnv, hueAt, isRainbow, RAINBOW, RAINBOW_CYCLE_MS, RAINBOW_TICK_MS, rainbowHex, startRainbow, type RainbowEnv } from "../rainbow";

/** Entorno falso: reloj y temporizadores de vitest, visibilidad a mano. */
const fakeEnv = (opts: { hidden?: boolean } = {}) => {
  let hidden = opts.hidden ?? false;
  const listeners = new Set<() => void>();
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
  };
  const setHidden = (h: boolean) => {
    hidden = h;
    listeners.forEach((l) => l());
  };
  return { env, setHidden, listeners };
};

describe("hueAt", () => {
  it.each([
    [0, 0],
    [5000, 90],
    [10_000, 180],
    [15_000, 270],
    [19_990, 359.82],
    [20_000, 0],
    [20_010, 0.18],
    [20_000 * 7 + 10_000, 180],
  ])("hueAt(%i) = %f°", (now, hue) => expect(hueAt(now)).toBeCloseTo(hue, 6));

  it("un ciclo completo dura 20 segundos", () => expect(RAINBOW_CYCLE_MS).toBe(20_000));

  it("repinta al menos 5 veces por segundo y cada paso avanza 3,6° o menos", () => {
    expect(RAINBOW_TICK_MS).toBeGreaterThan(0);
    expect(RAINBOW_TICK_MS).toBeLessThanOrEqual(200);
    for (let t = 0; t < RAINBOW_CYCLE_MS; t += RAINBOW_TICK_MS) {
      const step = (hueAt(t + RAINBOW_TICK_MS) - hueAt(t) + 360) % 360;
      expect(step).toBeLessThanOrEqual(3.6);
    }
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

  it("pinta al momento y luego en cada paso según la hora", () => {
    const { env } = fakeEnv();
    const paint = vi.fn();
    startRainbow(paint, env);
    expect(paint).toHaveBeenCalledTimes(1);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(0));
    vi.advanceTimersByTime(RAINBOW_TICK_MS - 1);
    expect(paint).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1);
    expect(paint).toHaveBeenCalledTimes(2);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(RAINBOW_TICK_MS));
  });

  it("en 20 s pasa por todos los colores y vuelve a empezar, en bucle", () => {
    const { env } = fakeEnv();
    const paint = vi.fn();
    startRainbow(paint, env);
    vi.advanceTimersByTime(40_000);
    const painted = paint.mock.calls.map(([hex]) => hex);
    for (const t of [0, 5000, 10_000, 15_000, 20_000, 25_000, 30_000, 35_000, 40_000]) expect(painted).toContain(rainbowHex(t));
    expect(rainbowHex(20_000)).toBe(rainbowHex(0));
    expect(new Set(painted.slice(0, painted.length / 2)).size).toBeGreaterThan(90);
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
    vi.advanceTimersByTime(RAINBOW_TICK_MS);
    expect(paint).toHaveBeenCalledTimes(3);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(30_000 + RAINBOW_TICK_MS));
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

  it("no consulta la preferencia de movimiento reducido: el arcoíris se anima igual", () => {
    const query = vi.fn(() => ({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() }));
    vi.stubGlobal("matchMedia", query);
    const env = browserRainbowEnv();
    const paint = vi.fn();
    vi.setSystemTime(0);
    const stop = startRainbow(paint, env);
    vi.advanceTimersByTime(5000);
    expect(paint).toHaveBeenLastCalledWith(rainbowHex(5000));
    expect(query).not.toHaveBeenCalled();
    expect(Object.keys(env).sort()).toEqual(["every", "hidden", "now", "onVisibility"]);
    stop();
  });
});
