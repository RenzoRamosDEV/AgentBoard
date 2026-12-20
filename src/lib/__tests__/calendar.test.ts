import { describe, expect, it } from "vitest";
import { dayLabels, heatTicks, monthLabels, yearTotal, yearWeeks } from "../calendar";

const day = (y: number, m: number, d: number) => `${y}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
const counts = (w: { count: number | null }[]) => w.map((c) => c.count);

describe("yearWeeks", () => {
  it("2026 (1 ene en jueves): de la semana del 1 ene a la del 31 dic, lunes a domingo", () => {
    const w = yearWeeks([], new Date(2026, 11, 20, 15));
    expect(w).toHaveLength(53);
    expect(w.every((x) => x.length === 7)).toBe(true);
    expect(w[0][0].date).toBe(day(2025, 12, 29));
    expect(w[0][3].date).toBe(day(2026, 1, 1));
    expect(w[52][3].date).toBe(day(2026, 12, 31));
    expect(w[52][6].date).toBe(day(2027, 1, 3));
  });

  it("los días de diciembre anterior en la primera columna quedan vacíos aunque haya datos", () => {
    const w = yearWeeks([{ date: day(2025, 12, 29), count: 5 }, { date: day(2026, 1, 1), count: 3 }], new Date(2026, 11, 20));
    expect(counts(w[0])).toEqual([null, null, null, 3, 0, 0, 0]);
  });

  it("hoy a mitad de año: hasta hoy cuenta (sin dato es 0) y los días futuros quedan vacíos", () => {
    const w = yearWeeks([{ date: day(2026, 6, 15), count: 7 }, { date: day(2026, 6, 16), count: 9 }], new Date(2026, 5, 15, 23));
    expect(w[24][0]).toEqual({ date: day(2026, 6, 15), count: 7 });
    expect(w[23][6]).toEqual({ date: day(2026, 6, 14), count: 0 });
    expect(w[24][1]).toEqual({ date: day(2026, 6, 16), count: null });
    expect(w[52][3].count).toBeNull();
  });

  it("hoy es 31 dic: el 31 cuenta y los días del año siguiente quedan vacíos", () => {
    const w = yearWeeks([{ date: day(2026, 12, 31), count: 2 }, { date: day(2027, 1, 1), count: 4 }], new Date(2026, 11, 31));
    expect(counts(w[52])).toEqual([0, 0, 0, 2, null, null, null]);
  });

  it("hoy es 1 ene: solo ese día cuenta", () => {
    const w = yearWeeks([{ date: day(2025, 12, 31), count: 8 }], new Date(2026, 0, 1));
    const live = w.flat().filter((c) => c.count !== null);
    expect(live).toEqual([{ date: day(2026, 1, 1), count: 0 }]);
  });

  it("1 ene en lunes (2029): sin huecos al principio; el 31 dic abre la última columna", () => {
    const w = yearWeeks([], new Date(2029, 11, 31));
    expect(w).toHaveLength(53);
    expect(w[0][0]).toEqual({ date: day(2029, 1, 1), count: 0 });
    expect(counts(w[52])).toEqual([0, null, null, null, null, null, null]);
  });

  it("1 ene en domingo (2023): seis huecos y el año acaba justo en domingo", () => {
    const w = yearWeeks([], new Date(2023, 11, 31));
    expect(w).toHaveLength(53);
    expect(counts(w[0])).toEqual([null, null, null, null, null, null, 0]);
    expect(w[52][6]).toEqual({ date: day(2023, 12, 31), count: 0 });
  });

  it("bisiesto 2028: incluye el 29 feb y termina en domingo 31 dic", () => {
    const w = yearWeeks([{ date: day(2028, 2, 29), count: 1 }], new Date(2028, 11, 31));
    expect(w).toHaveLength(53);
    expect(w[0][5].date).toBe(day(2028, 1, 1));
    expect(w[9][1]).toEqual({ date: day(2028, 2, 29), count: 1 });
    expect(w[52][6].date).toBe(day(2028, 12, 31));
  });

  it("bisiesto que empieza en domingo (2040) necesita 54 columnas", () => {
    const w = yearWeeks([], new Date(2040, 5, 1));
    expect(w).toHaveLength(54);
    expect(w[53][0].date).toBe(day(2040, 12, 31));
  });
});

describe("yearTotal", () => {
  const days = [
    { date: day(2025, 12, 31), count: 5 },
    { date: day(2026, 1, 1), count: 2 },
    { date: day(2026, 6, 15), count: 3 },
    { date: day(2026, 6, 16), count: 7 },
  ];
  it("suma solo los días del año en curso hasta hoy", () => expect(yearTotal(days, new Date(2026, 5, 15))).toBe(5));
  it("sin días es 0", () => expect(yearTotal([], new Date(2026, 5, 15))).toBe(0));
  it("datos de otro año no cuentan", () => expect(yearTotal(days, new Date(2027, 0, 1))).toBe(0));
});

describe("monthLabels", () => {
  it("de enero a diciembre, con «ene» en la primera columna aunque empiece en diciembre", () => {
    const labels = monthLabels(yearWeeks([], new Date(2026, 11, 20)), "es");
    expect(labels.map((l) => l.label)).toEqual(["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"]);
    expect(labels[0].col).toBe(0);
    // 2 feb 2026 es el primer lunes de febrero: semana 5
    expect(labels[1]).toEqual({ col: 5, label: "feb" });
    expect(labels[11]).toEqual({ col: 49, label: "dic" });
  });

  it("en inglés, con el año empezando en lunes", () => {
    const labels = monthLabels(yearWeeks([], new Date(2029, 0, 1)), "en");
    expect(labels[0]).toEqual({ col: 0, label: "Jan" });
    expect(labels).toHaveLength(12);
  });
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
