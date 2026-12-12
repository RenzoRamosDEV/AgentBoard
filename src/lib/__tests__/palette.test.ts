import { describe, expect, it } from "vitest";
import { moveSelection, normalize, searchPalette, type PaletteItem } from "../palette";

const item = (group: PaletteItem["group"], label: string, extra: Partial<PaletteItem> = {}): PaletteItem => ({ group, label, action: { type: "x", label }, ...extra });

describe("normalize", () => {
  it("sin mayúsculas ni acentos", () => expect(normalize("  Días ÁMBAR ")).toBe("dias ambar"));
});

describe("searchPalette", () => {
  const items = [
    item("Proyectos", "atlas-api", { hint: "$12.40" }),
    item("Pantallas", "Gasto diario"),
    item("Periodos", "7 días"),
    item("Sesiones", "a1b2c3", { keywords: "atlas-api main" }),
    item("Pantallas", "Por agente"),
  ];

  it("«7 dias» encuentra «7 días»", () => {
    expect(searchPalette(items, "7 dias").flatMap((g) => g.items.map((i) => i.label))).toEqual(["7 días"]);
  });

  it("agrupa en el orden Pantallas, Periodos, Proyectos, Sesiones", () => {
    expect(searchPalette(items, "").map((g) => g.group)).toEqual(["Pantallas", "Periodos", "Proyectos", "Sesiones"]);
  });

  it("busca también en las palabras clave y omite grupos vacíos", () => {
    const r = searchPalette(items, "ATL");
    expect(r.map((g) => [g.group, g.items.map((i) => i.label)])).toEqual([
      ["Proyectos", ["atlas-api"]],
      ["Sesiones", ["a1b2c3"]],
    ]);
  });

  it("como mucho 8 resultados por grupo", () => {
    const many = Array.from({ length: 12 }, (_, i) => item("Proyectos", `p${i}`));
    expect(searchPalette(many, "p")[0].items).toHaveLength(8);
  });

  it("sin coincidencias, lista vacía", () => expect(searchPalette(items, "kubectl")).toEqual([]));
});

describe("moveSelection", () => {
  it.each([
    [0, -1, 5, 0],
    [0, 1, 5, 1],
    [4, 1, 5, 4],
    [3, -1, 5, 2],
    [0, 1, 0, 0],
  ])("de %s con %s sobre %s → %s", (i, d, n, out) => expect(moveSelection(i, d, n)).toBe(out));
});
