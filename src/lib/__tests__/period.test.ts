import { describe, expect, it } from "vitest";
import { customRange, periodRange, previousRange, projectMonth, PERIODS } from "../period";
import conformance from "./period-conformance.json";

it.each(conformance)("calcula $period en $zone desde $now", ({ zone, period, now, from }) => {
  const previousZone = process.env.TZ;
  try {
    process.env.TZ = zone;
    const preset = PERIODS.find(({ kind }) => kind === period)!;
    expect(periodRange({ kind: preset.kind }, new Date(now))).toEqual(
      from === null ? {} : { from: Date.parse(from) },
    );
  } finally {
    if (previousZone === undefined) delete process.env.TZ;
    else process.env.TZ = previousZone;
  }
});

describe("periodRange", () => {
  const now = new Date(2026, 8, 25, 15, 0, 0); // 25 sep 2026, hora local

  it("cubre los últimos N días incluido hoy", () => {
    const r = periodRange({ kind: "7d" }, now);
    // desde el día 19 a las 00:00 locales
    expect(new Date(r.from!)).toEqual(new Date(2026, 8, 19, 0, 0, 0));
    expect(r.to).toBeUndefined();
  });

  it('"Todo" no pone límites', () => {
    expect(periodRange({ kind: "all" }, now)).toEqual({});
  });

  it("30 días arranca 29 días atrás a medianoche", () => {
    const r = periodRange({ kind: "30d" }, now);
    expect(new Date(r.from!)).toEqual(new Date(2026, 7, 27, 0, 0, 0));
  });

  it("ofrece hoy/7/30/60/90/todo", () => {
    expect(PERIODS.map((p) => p.kind)).toEqual(["today", "7d", "30d", "60d", "90d", "all"]);
  });

  it('"Hoy" empieza a las 00:00 locales de hoy', () => {
    const r = periodRange({ kind: "today" }, now);
    expect(new Date(r.from!)).toEqual(new Date(2026, 8, 25, 0, 0, 0));
  });
});

describe("projectMonth", () => {
  it("proyecta linealmente: 20 el día 10 de un mes de 30 → 60", () => {
    const day10 = new Date(2026, 8, 10, 12, 0, 0); // septiembre tiene 30 días
    expect(projectMonth(20, day10)).toBeCloseTo(60, 5);
  });
});

describe("previousRange", () => {
  it("30 días desde el 29 ago → del 30 jul al 28 ago incluidos", () => {
    const now = new Date(2026, 8, 27, 10, 0, 0); // 27 sep: el periodo empieza el 29 ago
    const r = previousRange({ kind: "30d" }, now)!;
    expect(new Date(r.from)).toEqual(new Date(2026, 6, 30, 0, 0, 0));
    expect(new Date(r.to)).toEqual(new Date(2026, 7, 29, 0, 0, 0)); // exclusivo
  });

  it('el anterior de "Hoy" es ayer entero', () => {
    const r = previousRange({ kind: "today" }, new Date(2026, 8, 27, 15, 0, 0))!;
    expect(new Date(r.from)).toEqual(new Date(2026, 8, 26, 0, 0, 0));
    expect(new Date(r.to)).toEqual(new Date(2026, 8, 27, 0, 0, 0));
  });

  it('"Todo" no tiene anterior', () => {
    expect(previousRange({ kind: "all" })).toBeNull();
  });
});

describe("rango personalizado", () => {
  it("de Desde a las 00:00 locales al inicio del día siguiente a Hasta", () => {
    expect(customRange("2026-12-01", "2026-12-03")).toEqual({
      kind: "custom",
      from: new Date(2026, 11, 1).getTime(),
      to: new Date(2026, 11, 4).getTime(),
    });
  });

  it("un solo día vale", () => {
    const r = customRange("2026-12-03", "2026-12-03")!;
    expect(r.to - r.from).toBe(864e5);
  });

  it("cruza el cambio de hora con días locales", () => {
    const r = customRange("2026-10-24", "2026-10-25")!;
    expect(new Date(r.to)).toEqual(new Date(2026, 9, 26));
  });

  it.each([
    ["2026-12-05", "2026-12-03"],
    ["", "2026-12-03"],
    ["2026-12-01", ""],
    ["2026-13-01", "2026-12-03"],
    ["ayer", "hoy"],
  ])("inválido con Desde %j y Hasta %j", (from, to) => expect(customRange(from, to)).toBeNull());

  it("periodRange usa sus límites y no tiene anterior", () => {
    const p = { kind: "custom" as const, from: 10, to: 20 };
    expect(periodRange(p)).toEqual({ from: 10, to: 20 });
    expect(previousRange(p)).toBeNull();
  });
});
