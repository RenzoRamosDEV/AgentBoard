import { describe, expect, it } from "vitest";
import { dayLabels, heatTicks, monthLabels, weeks } from "../calendar";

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

describe("heatTicks", () => {
  const days = (y: number, m: number, d: number, n: number) => Array.from({ length: n }, (_, i) => new Date(y, m - 1, d + i).getTime());
  const mondays = (y: number, m: number, d: number, n: number) => Array.from({ length: n }, (_, i) => new Date(y, m - 1, d + 7 * i).getTime());

  it("sin columnas, sin etiquetas", () => {
    expect(heatTicks([], false, "es")).toEqual([]);
  });

  it("por día: mes en la primera columna y en el día 1, número del día en los lunes", () => {
    // 25 nov (miércoles) … 20 dic
    expect(heatTicks(days(2026, 11, 25, 26), false, "es")).toEqual([
      { col: 0, label: "nov" },
      { col: 6, label: "dic" },
      { col: 12, label: "7" },
      { col: 19, label: "14" },
    ]);
  });

  it("un lunes lejos antes del cambio de mes se etiqueta y sale en orden de columna", () => {
    // 20 nov (viernes) … 5 dic: lunes 23 nov (col 3) sí; lunes 30 nov (col 10) choca con «dic» (col 11)
    expect(heatTicks(days(2026, 11, 20, 16), false, "es")).toEqual([
      { col: 0, label: "nov" },
      { col: 3, label: "23" },
      { col: 11, label: "dic" },
    ]);
  });

  it("la primera columna cede ante un mes que empieza a menos de 3 columnas", () => {
    expect(heatTicks(days(2026, 11, 29, 5), false, "es")).toEqual([{ col: 2, label: "dic" }]);
  });

  it("a 3 columnas del inicio de mes ambas etiquetas caben", () => {
    expect(heatTicks(days(2026, 11, 28, 5), false, "es")).toEqual([
      { col: 0, label: "nov" },
      { col: 3, label: "dic" },
    ]);
  });

  it("un lunes a 3 columnas del mes se etiqueta; a 2 no", () => {
    expect(heatTicks(days(2026, 5, 1, 4), false, "es")).toEqual([
      { col: 0, label: "may" },
      { col: 3, label: "4" },
    ]);
    expect(heatTicks(days(2026, 8, 1, 4), false, "es")).toEqual([{ col: 0, label: "ago" }]);
  });

  it("por semana solo meses, según el lunes de cada semana", () => {
    expect(heatTicks(mondays(2026, 10, 26, 7), true, "es")).toEqual([
      { col: 1, label: "nov" },
      { col: 6, label: "dic" },
    ]);
    expect(heatTicks(mondays(2026, 8, 3, 5), true, "es")).toEqual([{ col: 0, label: "ago" }]);
  });

  it("nombres del idioma", () => {
    expect(heatTicks(days(2026, 12, 1, 2), false, "en")).toEqual([{ col: 0, label: "Dec" }]);
  });
});
