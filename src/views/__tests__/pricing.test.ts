import { describe, expect, it } from "vitest";
import type { PriceRow } from "../../lib/api";
import { groupPrices, mergeOverrides, parsePrice } from "../Pricing";

describe("parsePrice", () => {
  it("acepta coma decimal y vacío como 0", () => {
    expect(parsePrice("1,25")).toBe(1.25);
    expect(parsePrice("")).toBe(0);
    expect(parsePrice(" 4 ")).toBe(4);
  });
  it("rechaza negativos y texto", () => {
    expect(parsePrice("-1")).toBeNull();
    expect(parsePrice("abc")).toBeNull();
  });
});

describe("mergeOverrides", () => {
  const cur = [{ model: "a", input: 1, output: 2, cacheRead: 0, cacheWrite: 0, cacheWrite1h: 0 }];
  it("añade y sustituye modelos", () => {
    const out = mergeOverrides(cur, { a: ["3", "4", "", "", ""], "kimi-k2": ["1", "4", "0.1", "", ""] })!;
    expect(out).toEqual([
      { model: "a", input: 3, output: 4, cacheRead: 0, cacheWrite: 0, cacheWrite1h: 0 },
      { model: "kimi-k2", input: 1, output: 4, cacheRead: 0.1, cacheWrite: 0, cacheWrite1h: 0 },
    ]);
  });
  it("un valor inválido anula el guardado", () => {
    expect(mergeOverrides(cur, { a: ["-3", "", "", "", ""] })).toBeNull();
  });
});

describe("groupPrices", () => {
  const row = (model: string, calls = 0, extra: Partial<PriceRow> = {}): PriceRow => ({ model, prices: [1, 2, 0, 0, 0], source: "default", calls, costUsd: calls / 100, opencode: false, ...extra });
  const rows = [
    row("modelo-nuevo", 0, { prices: null, source: "missing" }),
    row("kimi-k2", 148, { prices: null, source: "missing" }),
    row("gemini-2.5-pro", 0),
    row("big-pickle", 40, { prices: null, source: "reported", opencode: true }),
    row("o3", 80),
    row("gpt-5.4", 320),
    row("claude-haiku-4-5", 10),
    row("claude-opus-5-5", 20),
  ];
  const group = (brand: string, out: ReturnType<typeof groupPrices>) => out.groups.find((g) => g.brand === brand)!;

  it("deja arriba, en su orden, los modelos sin precio y los nuevos sin guardar", () => {
    const out = groupPrices(rows, ["modelo-nuevo"], {});
    expect(out.top.map((r) => r.model)).toEqual(["modelo-nuevo", "kimi-k2"]);
    expect(out.groups.flatMap((g) => g.rows.map((r) => r.model))).not.toContain("kimi-k2");
  });

  it("agrupa en orden Claude, GPT, OpenCode y Otros, ordenando dentro de cada marca", () => {
    const out = groupPrices(rows, [], {});
    expect(out.groups.map((g) => [g.brand, g.rows.map((r) => r.model)])).toEqual([
      ["claude", ["claude-opus-5-5", "claude-haiku-4-5"]],
      ["gpt", ["gpt-5.4", "o3"]],
      ["opencode", ["big-pickle"]],
      ["other", ["gemini-2.5-pro"]],
    ]);
  });

  it("no crea grupos vacíos", () => {
    expect(groupPrices([row("o3", 1)], [], {}).groups.map((g) => g.brand)).toEqual(["gpt"]);
  });

  it("suma las llamadas y el coste de cada grupo", () => {
    const gpt = group("gpt", groupPrices(rows, [], {}));
    expect(gpt.rows).toHaveLength(2);
    expect(gpt.calls).toBe(400);
    expect(gpt.costUsd).toBeCloseTo(4);
  });

  it("sin pulsar, abre los grupos con llamadas y pliega los demás", () => {
    expect(groupPrices(rows, [], {}).groups.map((g) => g.open)).toEqual([true, true, true, false]);
  });

  it("respeta lo que el usuario ha pulsado", () => {
    const out = groupPrices(rows, [], { gpt: false, other: true });
    expect([group("gpt", out).open, group("other", out).open]).toEqual([false, true]);
  });

  it("un grupo con cambios sin guardar se muestra abierto y no se puede plegar", () => {
    const out = groupPrices(rows, ["gemini-2.5-pro", "gpt-5.4"], { gpt: false });
    expect([group("other", out).open, group("other", out).dirty]).toEqual([true, true]);
    expect([group("gpt", out).open, group("gpt", out).dirty]).toEqual([true, true]);
    expect(group("claude", out).dirty).toBe(false);
  });
});
