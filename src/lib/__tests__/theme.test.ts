import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { accentSet } from "../accent";
import { RAINBOW, RAINBOW_CYCLE_MS, rainbowHex, type RainbowEnv } from "../rainbow";
import { ACCENT_KEY, applyAccent, applyTheme, cachedAccentSet, initialAccent, initialTheme, THEME_KEY } from "../theme";

/** Raíz y almacenamiento falsos, en memoria. */
const fakeRoot = () => {
  const props = new Map<string, string>();
  const attrs = new Map<string, string>();
  return { props, attrs, style: { setProperty: (k: string, v: string) => void props.set(k, v) }, setAttribute: (k: string, v: string) => void attrs.set(k, v) };
};
const fakeStorage = (init: Record<string, string> = {}) => {
  const m = new Map(Object.entries(init));
  return { m, getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};
const throwingStorage = () => ({
  getItem: (): string | null => {
    throw new Error("bloqueado");
  },
  setItem: () => {
    throw new Error("bloqueado");
  },
});

describe("applyAccent", () => {
  it("escribe el acento ajustado y su tinta, y guarda el elegido", () => {
    const root = fakeRoot();
    const storage = fakeStorage();
    const set = applyAccent("#3b4bd8", root, storage, "oscuro");
    expect(root.props.get("--accent")).toBe(set.accent);
    expect(set.accent).not.toBe("#3b4bd8");
    expect(root.props.get("--accent-ink")).toBe("#0f0f10");
    expect(storage.m.get(ACCENT_KEY)).toBe("#3b4bd8");
  });

  it("sin almacenamiento solo pinta", () => {
    const root = fakeRoot();
    applyAccent("#57c785", root, null, "oscuro");
    expect(root.props.get("--accent")).toBe("#57c785");
  });

  it("un almacenamiento que falla no impide pintar", () => {
    const root = fakeRoot();
    const broken = { getItem: () => null, setItem: () => { throw new Error("lleno"); } };
    applyAccent("#57c785", root, broken, "oscuro");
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
  });
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
  });
  afterEach(() => {
    applyAccent("#57c785", fakeRoot(), null, "oscuro");
    vi.useRealTimers();
  });

  it("pinta el tono de la hora ajustado a AA, guarda «rainbow» y lo va recorriendo", () => {
    const root = fakeRoot();
    const storage = fakeStorage();
    const set = applyAccent(RAINBOW, root, storage, "oscuro", env());
    expect(set.raw).toBe(RAINBOW);
    expect(root.props.get("--accent")).toBe(accentSet(rainbowHex(0)).accent);
    expect(root.props.get("--accent-ink")).toBe(accentSet(rainbowHex(0)).ink);
    expect(storage.m.get(ACCENT_KEY)).toBe(RAINBOW);
    vi.advanceTimersByTime(RAINBOW_CYCLE_MS / 4);
    expect(root.props.get("--accent")).toBe(accentSet(rainbowHex(RAINBOW_CYCLE_MS / 4)).accent);
  });

  it("elegir otro color deja el modo arcoíris", () => {
    const root = fakeRoot();
    applyAccent(RAINBOW, root, null, "oscuro", env());
    applyAccent("#57c785", root, null, "oscuro");
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(60_000);
    expect(root.props.get("--accent")).toBe("#57c785");
  });

  it("volver a aplicarlo no acumula temporizadores", () => {
    applyAccent(RAINBOW, fakeRoot(), null, "oscuro", env());
    applyAccent(RAINBOW, fakeRoot(), null, "oscuro", env());
    expect(vi.getTimerCount()).toBe(1);
  });
});

describe("acentos recordados", () => {
  it("dan el mismo resultado que accentSet y se calculan una vez por color y tema", () => {
    const a = cachedAccentSet("#3aa0f2", "oscuro");
    expect(a).toEqual(accentSet("#3aa0f2", "oscuro"));
    expect(cachedAccentSet("#3aa0f2", "oscuro")).toBe(a);
    expect(cachedAccentSet("#3aa0f2", "piedra")).toEqual(accentSet("#3aa0f2", "piedra"));
    expect(cachedAccentSet("#3aa0f2", "piedra")).not.toBe(a);
  });

  it("una vuelta completa del arcoíris repite los mismos objetos en la siguiente", () => {
    const lap = (start: number) => Array.from({ length: 200 }, (_, i) => cachedAccentSet(rainbowHex(start + i * 100), "oscuro"));
    const first = lap(0);
    const second = lap(RAINBOW_CYCLE_MS);
    expect(second.every((s, i) => s === first[i])).toBe(true);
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

describe("applyAccent según el tema", () => {
  it("en gris piedra pinta el acento ajustado a ese fondo y su tinta", () => {
    const root = fakeRoot();
    const set = applyAccent("#f2a33a", root, null, "piedra");
    expect(set).toEqual(accentSet("#f2a33a", "piedra"));
    expect(root.props.get("--accent")).toBe(accentSet("#f2a33a", "piedra").accent);
    expect(root.props.get("--accent")).not.toBe("#f2a33a");
    expect(root.props.get("--accent-ink")).toBe(accentSet("#f2a33a", "piedra").ink);
  });

  it("el blanco en gris piedra se queda blanco con tinta oscura", () => {
    const root = fakeRoot();
    applyAccent("#ffffff", root, null, "piedra");
    expect([root.props.get("--accent"), root.props.get("--accent-ink")]).toEqual(["#ffffff", "#2f3136"]);
  });

  it("el arcoíris en gris piedra se ajusta a ese fondo en cada tono", () => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
    const env: RainbowEnv = {
      now: () => Date.now(),
      every: (ms, fn) => {
        const id = setInterval(fn, ms);
        return () => clearInterval(id);
      },
      hidden: () => false,
      onVisibility: () => () => undefined,
    };
    const root = fakeRoot();
    const set = applyAccent(RAINBOW, root, null, "piedra", env);
    expect(set).toMatchObject({ raw: RAINBOW });
    expect(root.props.get("--accent")).toBe(accentSet(rainbowHex(0), "piedra").accent);
    vi.advanceTimersByTime(RAINBOW_CYCLE_MS / 4);
    expect(root.props.get("--accent")).toBe(accentSet(rainbowHex(RAINBOW_CYCLE_MS / 4), "piedra").accent);
    applyAccent("#57c785", root, null, "oscuro");
    vi.useRealTimers();
  });
});

describe("applyTheme", () => {
  it.each(["piedra", "oscuro"] as const)("marca la raíz con %s y lo recuerda en el equipo", (theme) => {
    const root = fakeRoot();
    const storage = fakeStorage();
    expect(applyTheme(theme, root, storage)).toBe(theme);
    expect(root.attrs.get("data-theme")).toBe(theme);
    expect(storage.m.get(THEME_KEY)).toBe(theme);
  });

  it.each(["dark", "Piedra", ""])("un tema desconocido (%j) se aplica como oscuro", (value) => {
    const root = fakeRoot();
    expect(applyTheme(value, root, null)).toBe("oscuro");
    expect(root.attrs.get("data-theme")).toBe("oscuro");
  });

  it("sin almacenamiento o con uno que falla, igualmente pinta", () => {
    const root = fakeRoot();
    applyTheme("piedra", root, throwingStorage());
    expect(root.attrs.get("data-theme")).toBe("piedra");
  });

  it("la clave es propia del tema", () => expect(THEME_KEY).toBe("agentboard.theme"));
});

describe("initialTheme: el primer pintado antes de leer los ajustes", () => {
  it.each([
    ["instalación nueva, sin nada guardado", {}, "piedra"],
    ["usuario existente: solo un acento guardado", { [ACCENT_KEY]: "#57c785" }, "oscuro"],
    ["usuario existente con arcoíris", { [ACCENT_KEY]: RAINBOW }, "oscuro"],
    ["un acento vacío también es de antes", { [ACCENT_KEY]: "" }, "oscuro"],
    ["tema guardado: piedra, aunque haya acento", { [THEME_KEY]: "piedra", [ACCENT_KEY]: "#57c785" }, "piedra"],
    ["tema guardado: oscuro", { [THEME_KEY]: "oscuro" }, "oscuro"],
    ["tema desconocido sin acento", { [THEME_KEY]: "dark" }, "piedra"],
    ["tema desconocido con acento", { [THEME_KEY]: "dark", [ACCENT_KEY]: "#57c785" }, "oscuro"],
    ["solo otras claves", { language: "fr" }, "piedra"],
  ])("%s → %s", (_, stored, expected) => expect(initialTheme(fakeStorage(stored as Record<string, string>))).toBe(expected));

  it("sin almacenamiento, piedra", () => expect(initialTheme(null)).toBe("piedra"));
  it("con un almacenamiento que falla, piedra", () => expect(initialTheme(throwingStorage())).toBe("piedra"));
});
