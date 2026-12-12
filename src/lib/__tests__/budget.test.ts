import { describe, expect, it } from "vitest";
import { budgetStatus } from "../budget";

const now = new Date(2026, 11, 12, 12); // 12 de 31 días

describe("budgetStatus", () => {
  it("dentro del límite", () => {
    expect(budgetStatus(100, 250, now)).toMatchObject({ pct: 0.4, over: false, exceed: 0, near: false });
  });
  it("al 80 % avisa", () => expect(budgetStatus(200, 250, now).near).toBe(true));
  it("justo en el límite no está superado", () => expect(budgetStatus(250, 250, now)).toMatchObject({ over: false, near: true }));
  it("superado con su exceso", () => {
    const s = budgetStatus(262.4, 250, now);
    expect(s.over).toBe(true);
    expect(s.exceed).toBeCloseTo(12.4, 6);
  });
  it("proyección a fin de mes", () => expect(budgetStatus(120, 250, now).projected).toBeCloseTo((120 / 12) * 31, 6));
  it("límite 0 o negativo: sin porcentaje", () => expect(budgetStatus(5, 0, now)).toMatchObject({ pct: 0, over: true }));
});
