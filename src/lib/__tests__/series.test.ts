import { describe, expect, it } from "vitest";
import { buckets, stackSeries } from "../series";
import type { SeriesPoint } from "../api";

const D = (d: number, h = 0) => new Date(2026, 11, d, h).getTime();
const p = (ts: number, key: string, costUsd: number): SeriesPoint => ({ ts, key, label: key.toUpperCase(), costUsd, calls: 1, outputTokens: 0 });

describe("buckets", () => {
  it("un cubo por día local entre from y to (to excluido)", () => {
    expect(buckets({ from: D(1), to: D(4) }, "day", [], D(12))).toEqual([D(1), D(2), D(3)]);
  });
  it("sin to, hasta hoy incluido", () => {
    expect(buckets({ from: D(10) }, "day", [], D(12, 15))).toEqual([D(10), D(11), D(12)]);
  });
  it("sin from, desde el primer punto", () => {
    expect(buckets({}, "day", [D(11, 9)], D(12, 15))).toEqual([D(11), D(12)]);
  });
  it("por horas", () => {
    expect(buckets({ from: D(12) }, "hour", [], D(12, 2) + 5)).toEqual([D(12, 0), D(12, 1), D(12, 2)]);
  });
  it("sin datos ni from: vacío", () => expect(buckets({}, "day", [], D(12))).toEqual([]));
});

describe("stackSeries", () => {
  const pts = [p(D(1), "codex", 2), p(D(1), "claude-code", 5), p(D(2), "claude-code", 1), p(D(1, 9), "codex", 1)];
  it("suma por cubo y clave, ordena las series y rellena cubos vacíos", () => {
    const bars = stackSeries(pts, [D(1), D(2), D(3)], "day", { order: (a, b) => a.localeCompare(b), color: (k) => `c-${k}`, label: (ts) => String(new Date(ts).getDate()) });
    expect(bars.map((b) => b.label)).toEqual(["1", "2", "3"]);
    expect(bars[0].segments).toEqual([
      { key: "claude-code", label: "CLAUDE-CODE", color: "c-claude-code", value: 5 },
      { key: "codex", label: "CODEX", color: "c-codex", value: 3 },
    ]);
    expect(bars[2].segments.every((s) => s.value === 0)).toBe(true);
  });
  it("con más series que el tope, las menores van a «Resto»", () => {
    const many = ["a", "b", "c"].map((k, i) => p(D(1), k, i + 1));
    const bars = stackSeries(many, [D(1)], "day", { order: () => 0, color: (k) => k, label: String, max: 2, restLabel: "Resto", restColor: "gris" });
    expect(bars[0].segments.map((s) => [s.key, s.value])).toEqual([
      ["c", 3],
      ["b", 2],
      ["__rest", 1],
    ]);
  });
});
