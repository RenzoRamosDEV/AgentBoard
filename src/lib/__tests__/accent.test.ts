import { describe, expect, it } from "vitest";
import { accentSet, contrast, DEFAULT_ACCENT, inkFor, parseHex, PRESETS } from "../accent";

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
    // Un paso menos no llegaba: el ajuste se detiene en el primero que cumple.
    expect(s.ratio).toBeLessThan(5.2);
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
