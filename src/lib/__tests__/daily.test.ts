import { describe, expect, it } from "vitest";
import { dailyStats } from "../daily";

describe("dailyStats", () => {
  const costs = [4, 0, 10, 2];
  it("total, media, mediana y día más caro sobre todos los días (incluidos los vacíos)", () => {
    expect(dailyStats(costs, null)).toEqual({ total: 16, mean: 4, median: 3, maxIndex: 2, overBudget: null });
  });
  it("mediana con número impar", () => expect(dailyStats([5, 1, 3], null).median).toBe(3));
  it("días por encima del presupuesto (estricto)", () => expect(dailyStats(costs, 4).overBudget).toBe(1));
  it("sin días", () => expect(dailyStats([], 5)).toEqual({ total: 0, mean: 0, median: 0, maxIndex: -1, overBudget: 0 }));
});
