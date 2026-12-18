import { describe, expect, it } from "vitest";
import { barGap, barWidth, contribLevel, heatLevel, axisScale, movingAverage7, sparkPaths, stackedAreaPaths, stackedMax, topAndRest, slotBar } from "../chart";

describe("axisScale", () => {
  it.each([
    [15, [0, 5, 10, 15]],
    [11.2, [0, 5, 10, 15]],
    [7, [0, 2, 4, 6, 8]],
    [300, [0, 100, 200, 300]],
    [262.4, [0, 100, 200, 300]],
    [42, [0, 10, 20, 30, 40, 50]],
    [1, [0, 0.2, 0.4, 0.6, 0.8, 1]],
    [0.03, [0, 0.01, 0.02, 0.03]],
  ])("importes hasta %s → %j", (v, ticks) => {
    expect(axisScale(v)).toEqual({ max: ticks[ticks.length - 1], ticks });
  });

  it.each([
    [5, [0, 1, 2, 3, 4, 5]],
    [4, [0, 1, 2, 3, 4]],
    [1, [0, 1]],
    [12, [0, 5, 10, 15]],
    [23, [0, 5, 10, 15, 20, 25]],
  ])("conteos hasta %s → %j, solo enteros", (v, ticks) => {
    expect(axisScale(v, { integer: true }).ticks).toEqual(ticks);
  });

  it("nunca deja el valor por encima del máximo ni pasa de 5 tramos", () => {
    for (let v = 0.01; v < 5000; v *= 1.37) {
      for (const integer of [false, true]) {
        const { max, ticks } = axisScale(v, { integer });
        expect(max).toBeGreaterThanOrEqual(v);
        expect(ticks.length - 1).toBeLessThanOrEqual(5);
        if (integer) expect(ticks.every(Number.isInteger)).toBe(true);
      }
    }
  });

  it("sin datos, un eje de 0 a 1", () => {
    expect(axisScale(0, { integer: true })).toEqual({ max: 1, ticks: [0, 1] });
    expect(axisScale(-3).max).toBe(1);
  });

  describe("con un número fijo de tramos", () => {
    it.each([
      // múltiplo exacto: el paso justo
      [15, 3, [0, 5, 10, 15]],
      // un pelo por encima del múltiplo: el siguiente paso redondo
      [15.01, 3, [0, 10, 20, 30]],
      [4, 4, [0, 1, 2, 3, 4]],
      [4.2, 4, [0, 2, 4, 6, 8]],
      // un solo tramo
      [7, 1, [0, 10]],
      // valores diminutos
      [0.003, 3, [0, 0.001, 0.002, 0.003]],
      // sin datos: como si el valor fuera 1
      [0, 2, [0, 0.5, 1]],
      [-3, 2, [0, 0.5, 1]],
    ])("axisScale(%s, { intervals: %s }) → %j", (v, intervals, ticks) => {
      expect(axisScale(v, { intervals })).toEqual({ max: ticks[ticks.length - 1], ticks });
    });

    it("siempre tantos tramos como se piden y el valor dentro del eje", () => {
      for (const intervals of [1, 2, 3, 5, 6, 7, 10])
        for (const v of [0.07, 1, 3.3, 9.99, 42, 1234.5]) {
          const { max, ticks } = axisScale(v, { intervals });
          expect(ticks).toHaveLength(intervals + 1);
          expect(max).toBeGreaterThanOrEqual(v);
        }
    });

    it("un número de tramos no válido cuenta como un tramo", () => {
      expect(axisScale(7, { intervals: 0 })).toEqual({ max: 10, ticks: [0, 10] });
      expect(axisScale(7, { intervals: Number.NaN })).toEqual({ max: 10, ticks: [0, 10] });
    });

    it("con tramos fraccionarios se queda con la parte entera", () => {
      expect(axisScale(15, { intervals: 3.9 })).toEqual({ max: 15, ticks: [0, 5, 10, 15] });
    });
  });
});

describe("barGap", () => {
  it.each([
    [1, 3],
    [40, 3],
    [41, 2],
    [100, 2],
    [101, 1],
  ])("%s barras → %s px", (n, gap) => expect(barGap(n)).toBe(gap));
});

describe("heatLevel", () => {
  it.each([
    [0, 0],
    [0.19, 1],
    [0.2, 2],
    [0.44, 2],
    [0.45, 3],
    [0.69, 3],
    [0.7, 4],
    [1, 4],
  ])("fracción %s → nivel %s", (f, level) => expect(heatLevel(f * 10, 10)).toBe(level));

  it("con máximo 0 todo es nivel 0", () => expect(heatLevel(0, 0)).toBe(0));
  it("el máximo $10 y una celda de $5 → nivel 3", () => expect(heatLevel(5, 10)).toBe(3));
  it("un valor positivo minúsculo no es nivel 0", () => expect(heatLevel(0.001, 10)).toBe(1));
});

describe("contribLevel", () => {
  it.each([
    [0, 0],
    [1, 1],
    [3, 1],
    [4, 2],
    [6, 2],
    [7, 3],
    [10, 3],
    [11, 4],
    [40, 4],
  ])("%s contribuciones → nivel %s", (n, level) => expect(contribLevel(n)).toBe(level));
});

describe("movingAverage7", () => {
  it("media de hasta los 7 últimos días, incluido el actual", () => {
    expect(movingAverage7([7, 7, 7, 7, 7, 7, 7, 14])).toEqual([7, 7, 7, 7, 7, 7, 7, 8]);
    expect(movingAverage7([2, 4])).toEqual([2, 3]);
    expect(movingAverage7([])).toEqual([]);
  });
});

describe("topAndRest", () => {
  const items = [5, 1, 9, 3, 7, 2].map((v, i) => ({ key: `m${i}`, label: `m${i}`, value: v }));
  it("los 4 mayores y el resto sumado", () => {
    expect(topAndRest(items, 4, "Resto")).toEqual([
      { key: "m2", label: "m2", value: 9 },
      { key: "m4", label: "m4", value: 7 },
      { key: "m0", label: "m0", value: 5 },
      { key: "m3", label: "m3", value: 3 },
      { key: "__rest", label: "Resto", value: 3 },
    ]);
  });
  it("sin resto si caben", () => expect(topAndRest(items.slice(0, 4), 4, "Resto")).toHaveLength(4));
  it("con 5 elementos el quinto también va a Resto", () => expect(topAndRest(items.slice(0, 5), 4, "Resto").at(-1)).toEqual({ key: "__rest", label: "Resto", value: 1 }));
});

describe("sparkPaths", () => {
  it("serie vacía: sin trazos", () => expect(sparkPaths([], 220, 40)).toEqual({ line: "", area: "" }));
  it("un punto: centrado y en lo alto", () =>
    expect(sparkPaths([5], 220, 40)).toEqual({ line: "M110.0,4.0", area: "M0,40L110.0,4.0L220,40Z" }));
  it("todos ceros: línea plana pegada al suelo", () =>
    expect(sparkPaths([0, 0, 0], 220, 40)).toEqual({ line: "M0.0,38.0L110.0,38.0L220.0,38.0", area: "M0,40L0.0,38.0L110.0,38.0L220.0,38.0L220,40Z" }));
  it("valores normales: el máximo arriba, el cero abajo y proporcional en medio", () =>
    expect(sparkPaths([0, 2, 1], 220, 40)).toEqual({ line: "M0.0,38.0L110.0,4.0L220.0,21.0", area: "M0,40L0.0,38.0L110.0,4.0L220.0,21.0L220,40Z" }));
  it("respeta el ancho y el alto pedidos", () => expect(sparkPaths([1, 1], 100, 20).line).toBe("M0.0,4.0L100.0,4.0"));
});

describe("barWidth", () => {
  it.each([
    [0, 0, "0%"],
    [5, 0, "0%"],
    [0, 4, "0%"],
    [1, 4, "25%"],
    [1, 3, "33.3%"],
    [4, 4, "100%"],
  ])("%s de %s → %s", (part, whole, out) => expect(barWidth(part, whole)).toBe(out));
});

describe("stackedMax", () => {
  it("sin series: 0", () => expect(stackedMax([])).toBe(0));
  it("una sola serie: su máximo", () => expect(stackedMax([[1, 3]])).toBe(3));
  it("la mayor suma apilada de un mismo punto, no el mayor valor suelto ni la suma total", () => expect(stackedMax([[2, 1], [0, 3]])).toBe(4));
});

describe("stackedAreaPaths", () => {
  it("serie vacía: sin bandas", () => expect(stackedAreaPaths([], 100, 40, 4)).toEqual([]));
  it("un solo punto: banda plana de lado a lado", () =>
    expect(stackedAreaPaths([[5]], 100, 40, 10)).toEqual([{ line: "M0.0,20.0L100.0,20.0", area: "M0.0,20.0L100.0,20.0L100.0,40.0L0.0,40.0Z" }]));
  it("todo ceros y máximo 0: bandas pegadas a la base, sin NaN", () =>
    expect(stackedAreaPaths([[0, 0], [0, 0]], 100, 40, 0)).toEqual([
      { line: "M0.0,40.0L100.0,40.0", area: "M0.0,40.0L100.0,40.0L100.0,40.0L0.0,40.0Z" },
      { line: "M0.0,40.0L100.0,40.0", area: "M0.0,40.0L100.0,40.0L100.0,40.0L0.0,40.0Z" },
    ]));
  it("dos agentes, un día solo de uno: cada banda se apoya en la anterior", () =>
    expect(stackedAreaPaths([[2, 1], [0, 3]], 100, 40, 4)).toEqual([
      { line: "M0.0,20.0L100.0,30.0", area: "M0.0,20.0L100.0,30.0L100.0,40.0L0.0,40.0Z" },
      { line: "M0.0,20.0L100.0,0.0", area: "M0.0,20.0L100.0,0.0L100.0,30.0L0.0,20.0Z" },
    ]));
  it("puntos repartidos a lo ancho con aristas rectas", () => expect(stackedAreaPaths([[0, 4, 2]], 100, 40, 4)[0].line).toBe("M0.0,40.0L50.0,0.0L100.0,20.0"));
});

describe("slotBar", () => {
  it("con hueco ancho la barra se limita a 28 px y queda centrada", () => {
    expect(slotBar(712, 3)).toEqual({ offset: 342, width: 28 });
    expect(slotBar(31, 3)).toEqual({ offset: 1.5, width: 28 });
  });

  it("con hueco estrecho ocupa el hueco menos la separación", () => {
    expect(slotBar(30, 3)).toEqual({ offset: 1.5, width: 27 });
    expect(slotBar(23.7, 3).width).toBeCloseTo(20.7);
  });

  it("nunca baja de 1 px", () => {
    expect(slotBar(1, 3)).toEqual({ offset: 0, width: 1 });
  });
});
