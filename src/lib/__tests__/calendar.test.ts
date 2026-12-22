import { describe, expect, it } from "vitest";
import { dayLabels, monthLabels, weeks } from "../calendar";

const today = new Date(2026, 11, 12, 15); // sábado 12 dic 2026
const day = (y: number, m: number, d: number) => `${y}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;

describe("weeks", () => {
  it("26 semanas de lunes a domingo con la de hoy al final", () => {
    const w = weeks([], 26, today);
    expect(w).toHaveLength(26);
    expect(w.every((x) => x.length === 7)).toBe(true);
    expect(w[25][0].date).toBe(day(2026, 12, 7)); // lunes de esta semana
    expect(w[25][5].date).toBe(day(2026, 12, 12)); // hoy, sábado
    expect(w[0][0].date).toBe(day(2026, 6, 15));
  });

  it("53 semanas para el año", () => {
    const w = weeks([], 53, today);
    expect(w).toHaveLength(53);
    expect(w[0][0].date).toBe(day(2025, 12, 8));
  });

  it("cuenta por día; sin dato es 0 y los días futuros quedan vacíos", () => {
    const w = weeks([{ date: day(2026, 12, 3), count: 12 }], 2, today);
    expect(w[0][3]).toEqual({ date: day(2026, 12, 3), count: 12 });
    expect(w[1][0].count).toBe(0);
    expect(w[1][6]).toEqual({ date: day(2026, 12, 13), count: null });
  });

  it("con hoy en domingo la semana actual está completa", () => {
    const w = weeks([], 1, new Date(2026, 11, 13));
    expect(w[0].map((c) => c.count)).toEqual([0, 0, 0, 0, 0, 0, 0]);
  });
});

describe("monthLabels", () => {
  it("una etiqueta en la columna donde cambia el mes", () => {
    const labels = monthLabels(weeks([], 26, today), "es");
    expect(labels.map((l) => l.label)).toEqual(["jun", "jul", "ago", "sep", "oct", "nov", "dic"]);
    expect(labels[0].col).toBe(0);
    // 6 jul 2026 es el primer lunes de julio: semana 3
    expect(labels[1].col).toBe(3);
  });

  it("en inglés", () => expect(monthLabels(weeks([], 5, today), "en").map((l) => l.label)).toEqual(["Nov", "Dec"]));
});

describe("dayLabels", () => {
  it.each([
    ["es", ["L", "", "X", "", "V", "", ""]],
    ["en", ["M", "", "W", "", "F", "", ""]],
    ["pt", ["S", "", "Q", "", "S", "", ""]],
    ["fr", ["L", "", "M", "", "V", "", ""]],
  ] as const)("%s", (lang, labels) => expect(dayLabels(lang)).toEqual(labels));
});
