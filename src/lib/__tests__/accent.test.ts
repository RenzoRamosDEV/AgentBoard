import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { accentSet, contrast, DEFAULT_ACCENT, inkFor, parseHex, PRESETS } from "../accent";
import { RAINBOW_CYCLE_MS, rainbowHex } from "../rainbow";

describe("parseHex", () => {
  it.each([
    ["#f2a33a", "#f2a33a"],
    ["#F2A33A", "#f2a33a"],
    ["#abc", "#aabbcc"],
    ["  #abc ", "#aabbcc"],
  ])("%s → %s", (input, out) => expect(parseHex(input)).toBe(out));

  it.each(["", "f2a33a", "#f2a33", "#gggggg", "#f2a33a0", "#ab"])("rechaza %j", (input) => expect(parseHex(input)).toBeNull());
});

describe("contrast", () => {
  it("blanco sobre negro es 21 y es simétrico", () => {
    expect(contrast("#ffffff", "#000000")).toBeCloseTo(21, 5);
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 5);
  });
  it("usa el tramo lineal por debajo de 0.03928", () => {
    // #0a0a0a: 10/255 = 0.0392 → lineal; luminancia 0.003035
    expect(contrast("#0a0a0a", "#000000")).toBeCloseTo((0.0030353 + 0.05) / 0.05, 3);
  });
});

describe("accentSet", () => {
  it("con entrada no válida usa el acento por defecto", () => {
    const s = accentSet("azul");
    expect(s).toMatchObject({ accent: DEFAULT_ACCENT, raw: DEFAULT_ACCENT, adjusted: false, ink: "#0f0f10" });
  });

  it("el naranja por defecto no necesita ajuste", () => {
    const s = accentSet("#f2a33a");
    expect(s).toEqual({ accent: "#f2a33a", raw: "#f2a33a", adjusted: false, ratio: 9.2, ink: "#0f0f10" });
  });

  it("acepta #RGB", () => expect(accentSet("#fff").raw).toBe("#ffffff"));

  it("aclara el azul oscuro hasta AA", () => {
    const s = accentSet("#3b4bd8");
    expect(s.adjusted).toBe(true);
    expect(s.raw).toBe("#3b4bd8");
    expect(s.accent).not.toBe("#3b4bd8");
    expect(contrast(s.accent, "#0f0f10")).toBeGreaterThanOrEqual(4.5);
    // --surface-3 es el fondo más exigente; el ajuste se detiene en el primer paso que cumple en él.
    expect(contrast(s.accent, "#232326")).toBeGreaterThanOrEqual(4.5);
    expect(contrast(s.accent, "#232326")).toBeLessThan(5.2);
    expect(s.ratio).toBe(Math.round(contrast(s.accent, "#0f0f10") * 10) / 10);
  });

  it("el negro también acaba con contraste AA", () => {
    const s = accentSet("#000000");
    expect(s.adjusted).toBe(true);
    expect(contrast(s.accent, "#0f0f10")).toBeGreaterThanOrEqual(4.5);
  });

  it("como mucho 30 pasos", () => {
    const s = accentSet("#000000", 4.5, 2);
    // 2 pasos del 6 % sobre el negro: 255·(1 − 0.94²) ≈ 29.7 → #1e1e1e
    expect(s.accent).toBe("#1e1e1e");
  });
});

describe("inkFor", () => {
  it("texto oscuro sobre colores claros y blanco sobre oscuros", () => {
    expect(inkFor("#f2a33a")).toBe("#0f0f10");
    expect(inkFor("#3b4bd8")).toBe("#ffffff");
  });
});

describe("PRESETS", () => {
  it("nueve colores en orden, el primero el de por defecto", () => {
    expect(PRESETS.map((p) => p.hex)).toEqual(["#f2a33a", "#e8c547", "#57c785", "#3cc7c0", "#5b9cf5", "#7c86f0", "#a77cf0", "#ec6fb0", "#f2735e"]);
    expect(PRESETS.map((p) => p.name)).toEqual(["Naranja", "Ámbar", "Verde", "Turquesa", "Azul", "Índigo", "Violeta", "Rosa", "Coral"]);
  });
});

describe("accentSet: AA sobre todos los fondos con texto de acento", () => {
  const tokens = readFileSync(fileURLToPath(new URL("../../styles/tokens.css", import.meta.url)), "utf8");
  const SURFACES = ["#0f0f10", "#161618", "#1c1c1f", "#232326"];
  const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const hexOf = (c: number[]) => `#${c.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;
  /** `color-mix(in srgb, accent 16%, bg)`, como `--accent-soft` (segmento elegido, chips, logo). */
  const soft = (accent: string) => hexOf(rgb(accent).map((c, i) => c * 0.16 + rgb("#0f0f10")[i] * 0.84));
  const backgroundsFor = (accent: string) => [...SURFACES, soft(accent)];
  const worst = (accent: string) => Math.min(...backgroundsFor(accent).map((bg) => contrast(accent, bg)));

  it("los fondos del test son los de tokens.css", () => {
    expect(tokens).toContain("--bg:#0f0f10; --surface-1:#161618; --surface-2:#1c1c1f; --surface-3:#232326;");
    expect(tokens).toContain("--accent-soft:color-mix(in srgb, var(--accent) 16%, var(--bg));");
  });

  it.each([
    [129_540, "fondo base, por el redondeo"],
    [120_000, "segmento elegido (--accent-soft)"],
  ])("arcoíris en t=%i ms llega a AA (%s)", (t) => expect(worst(accentSet(rainbowHex(t)).accent)).toBeGreaterThanOrEqual(4.5));

  it("arcoíris: cada 10 ms del ciclo llega a AA en todos los fondos", () => {
    for (let t = 0; t < RAINBOW_CYCLE_MS; t += 10) {
      const { accent } = accentSet(rainbowHex(t));
      const ratio = worst(accent);
      if (ratio < 4.5) expect({ t, accent, ratio }).toBeUndefined();
    }
  });

  it("los preajustes ya cumplen en todos los fondos y no cambian", () => {
    for (const { hex } of PRESETS) {
      expect(worst(hex)).toBeGreaterThanOrEqual(4.5);
      expect(accentSet(hex)).toMatchObject({ accent: hex, adjusted: false });
    }
  });

  it("un color que solo falla sobre las superficies se aclara hasta cumplir en todas", () => {
    // #6c6cf0: ≥ 4.5 sobre el fondo base pero no sobre --surface-3.
    expect(contrast("#6c6cf0", "#0f0f10")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#6c6cf0", "#232326")).toBeLessThan(4.5);
    const s = accentSet("#6c6cf0");
    expect(s.adjusted).toBe(true);
    expect(worst(s.accent)).toBeGreaterThanOrEqual(4.5);
  });
});
