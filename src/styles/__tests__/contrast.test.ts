import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const tokens = readFileSync(new URL("../tokens.css", import.meta.url), "utf8");
const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");

const token = (name: string) => tokens.match(new RegExp(`${name}:\\s*(#[0-9a-f]{6})`, "i"))![1];
const rule = (css: string, selector: string) => css.match(new RegExp(`(?:^|\\n)${selector.replace(".", "\\.")}\\s*\\{([^}]*)\\}`))![1];
const colorOf = (selector: string) => token(rule(app, selector).match(/(?:^|;)\s*color:\s*var\((--[\w-]+)\)/)![1]);

/** Contraste WCAG 2 entre dos colores `#rrggbb`. */
function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const [r, g, bl] = [1, 3, 5].map((i) => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

describe("contraste del texto secundario", () => {
  it("la fórmula da los valores de referencia", () => {
    expect(contrast("#ffffff", "#000000")).toBeCloseTo(21, 5);
    expect(contrast("#5d5d63", "#161618")).toBeLessThan(4.5);
  });

  // `.faint` se usa en tarjetas y tablas (surface-1, surface-2 al pasar el ratón) y en la bandeja (bg).
  it.each(["--bg", "--surface-1", "--surface-2"])("el texto .faint llega a 4,5:1 sobre %s", (bg) => {
    expect(contrast(colorOf(".faint"), token(bg))).toBeGreaterThanOrEqual(4.5);
  });

  it("el gris tenue sigue en las marcas que no son texto", () => {
    expect(rule(app, ".meter-neutral > span")).toContain("var(--text-faint)");
  });
});

describe("contraste en gris piedra", () => {
  const piedra = tokens.slice(tokens.indexOf(':root[data-theme="piedra"]'));
  const piedraToken = (name: string) => piedra.match(new RegExp(`${name}:\\s*(#[0-9a-f]{6})`, "i"))![1];
  const varOf = (selector: string) => rule(app, selector).match(/(?:^|;)\s*color:\s*var\((--[\w-]+)\)/)![1];

  // Las mismas superficies que en oscuro: tarjetas y tablas (surface-1, surface-2 al pasar el ratón) y la bandeja (bg).
  it.each(["--bg", "--surface-1", "--surface-2"])("el texto .faint llega a 4,5:1 sobre %s", (bg) => {
    expect(contrast(piedraToken(varOf(".faint")), piedraToken(bg))).toBeGreaterThanOrEqual(4.5);
  });

  it("la jerarquía de textos se mantiene: cada nivel contrasta más que el siguiente", () => {
    const levels = ["--text-primary", "--text-secondary", "--text-label", "--text-muted", "--text-faint"].map((t) => contrast(piedraToken(t), piedraToken("--bg")));
    expect(levels).toEqual([...levels].sort((a, b) => b - a));
    expect(new Set(levels).size).toBe(levels.length);
  });

  it("el placeholder se distingue del fondo del campo como en oscuro", () => {
    expect(contrast(piedraToken("--placeholder"), piedraToken("--bg"))).toBeGreaterThanOrEqual(contrast(token("--placeholder"), token("--bg")) - 0.3);
  });
});
