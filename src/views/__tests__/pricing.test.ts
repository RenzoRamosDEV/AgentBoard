import { describe, expect, it } from "vitest";
import type { PriceRow, PriceSource } from "../../lib/api";
import { fmt } from "../../lib/format";
import { setLang } from "../../lib/i18n";
import { catalogStatusText, formatPrice, groupPrices, missingPricesText, parsePrice, refreshCatalog, SOURCES } from "../Pricing";
import { createQueryStore } from "../../lib/query";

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

describe("formatPrice", () => {
  it("muestra el precio sin ruido de coma flotante", () => {
    expect(formatPrice(3.0000000000000004)).toBe("3");
    expect(formatPrice(0.075)).toBe("0.075");
    expect(formatPrice(0)).toBe("0");
    expect(formatPrice(12.5)).toBe("12.5");
  });
});

describe("groupPrices", () => {
  const row = (model: string, calls = 0, extra: Partial<PriceRow> = {}): PriceRow => ({ model, prices: [1, 2, 0, 0, 0], source: "litellm", calls, costUsd: calls / 100, opencode: false, ...extra });
  const rows = [
    row("modelo-local", 12, { prices: null, source: "missing" }),
    row("kimi-k2", 148, { prices: null, source: "missing" }),
    row("gemini-2.5-pro", 0),
    row("big-pickle", 40, { prices: null, source: "reported", opencode: true }),
    row("o3", 80),
    row("gpt-5.4", 320),
    row("claude-haiku-4-5", 10),
    row("claude-opus-5-5", 20),
  ];
  const group = (brand: string, out: ReturnType<typeof groupPrices>) => out.groups.find((g) => g.brand === brand)!;

  it("deja arriba, en su orden, los modelos sin precio", () => {
    const out = groupPrices(rows, {});
    expect(out.top.map((r) => r.model)).toEqual(["modelo-local", "kimi-k2"]);
    expect(out.groups.flatMap((g) => g.rows.map((r) => r.model))).not.toContain("kimi-k2");
  });

  it("agrupa en orden Claude, GPT, OpenCode y Otros, ordenando dentro de cada marca", () => {
    const out = groupPrices(rows, {});
    expect(out.groups.map((g) => [g.brand, g.rows.map((r) => r.model)])).toEqual([
      ["claude", ["claude-opus-5-5", "claude-haiku-4-5"]],
      ["gpt", ["gpt-5.4", "o3"]],
      ["opencode", ["big-pickle"]],
      ["other", ["gemini-2.5-pro"]],
    ]);
  });

  it("no crea grupos vacíos", () => {
    expect(groupPrices([row("o3", 1)], {}).groups.map((g) => g.brand)).toEqual(["gpt"]);
  });

  it("suma las llamadas y el coste de cada grupo", () => {
    const gpt = group("gpt", groupPrices(rows, {}));
    expect(gpt.rows).toHaveLength(2);
    expect(gpt.calls).toBe(400);
    expect(gpt.costUsd).toBeCloseTo(4);
  });

  it("sin pulsar, abre los grupos con llamadas y pliega los demás", () => {
    expect(groupPrices(rows, {}).groups.map((g) => g.open)).toEqual([true, true, true, false]);
  });

  it("respeta lo que el usuario ha pulsado", () => {
    const out = groupPrices(rows, { gpt: false, other: true });
    expect([group("gpt", out).open, group("other", out).open]).toEqual([false, true]);
  });

  it("los grupos no tienen estado de edición", () => {
    expect(groupPrices(rows, {}).groups.every((g) => !("dirty" in g))).toBe(true);
  });
});

describe("orígenes y catálogo", () => {
  const row = (model: string, source: PriceSource, calls = 0): PriceRow => ({ model, prices: [1, 2, 0, 0, 0], source, calls, costUsd: calls / 100, opencode: false });

  it("cada origen tiene etiqueta y ya no existen «Por defecto» ni «Editado»", () => {
    const sources: PriceSource[] = ["litellm", "snapshot", "manual", "modelsdev", "local", "reported", "missing"];
    expect(Object.keys(SOURCES).sort()).toEqual([...sources].sort());
    expect([SOURCES.litellm.label, SOURCES.modelsdev.label, SOURCES.snapshot.label, SOURCES.manual.label]).toEqual(["LiteLLM", "models.dev", "Snapshot", "Manual"]);
  });

  it("un modelo local se etiqueta como gratis y no cuenta como sin precio", () => {
    setLang("es");
    expect(SOURCES.local).toEqual({ label: "Local (gratis)", className: "src-local" });
    const out = groupPrices([row("llama3.1:8b", "local", 4), row("kimi-k2", "missing", 1)], {});
    expect(out.top.map((r) => r.model)).toEqual(["kimi-k2"]);
    expect(out.groups.flatMap((g) => g.rows.map((r) => r.model))).toEqual(["llama3.1:8b"]);
  });

  it("reparte por marca los precios de cualquier origen del catálogo", () => {
    const out = groupPrices([row("claude-x", "snapshot", 1), row("gpt-x", "manual", 1), row("gemini-x", "modelsdev", 1), row("kimi-k2", "missing", 1)], {});
    expect(out.top.map((r) => r.model)).toEqual(["kimi-k2"]);
    expect(out.groups.map((g) => [g.brand, g.rows.map((r) => r.model)])).toEqual([
      ["claude", ["claude-x"]],
      ["gpt", ["gpt-x"]],
      ["other", ["gemini-x"]],
    ]);
  });

  it("una marca sin llamadas en el filtro aparece plegada", () => {
    const out = groupPrices([row("kimi-k2", "litellm", 0), row("claude-x", "litellm", 2)], {});
    const other = out.groups.find((g) => g.brand === "other")!;
    expect([other.rows.map((r) => r.model), other.open]).toEqual([["kimi-k2"], false]);
  });

  it("el aviso de modelos sin precio no invita a escribir precios", () => {
    setLang("es");
    const one = [row("kimi-k2", "missing", 1500)];
    expect(missingPricesText(one)).toBe(`1 modelo sin precio (kimi-k2) · ${fmt.int(1500)} llamadas se cuentan a $0.`);
    const two = [row("kimi-k2", "missing", 2), row("modelo-local", "missing", 3)];
    expect(missingPricesText(two)).toBe("2 modelos sin precio (kimi-k2, modelo-local) · 5 llamadas se cuentan a $0.");
    expect(missingPricesText([])).toBeNull();
  });

  it("el estado del catálogo dice su origen y su fecha", () => {
    setLang("es");
    const at = Date.UTC(2026, 11, 12, 10);
    expect(catalogStatusText({ catalog: "cache", updatedAt: at })).toBe(`Catálogo: en caché · actualizado ${fmt.date(at)}`);
    expect(catalogStatusText({ catalog: "live", updatedAt: at })).toContain("en vivo");
    expect(catalogStatusText({ catalog: "snapshot", updatedAt: at })).toContain("integrado");
  });
});


describe("refreshCatalog", () => {
  const status = { catalog: "live" as const, updatedAt: 1_800_000_000_000 };

  it("tras actualizar el catálogo invalida las consultas, aunque no cambie ningún precio", async () => {
    const store = createQueryStore();
    const before = store.generation();
    expect(await refreshCatalog(async () => status, store)).toEqual(status);
    expect(store.generation()).toBeGreaterThan(before);
  });

  it("si la actualización falla no invalida nada y propaga el error", async () => {
    const store = createQueryStore();
    const before = store.generation();
    await expect(refreshCatalog(async () => Promise.reject(new Error("HTTP 503")), store)).rejects.toThrow("HTTP 503");
    expect(store.generation()).toBe(before);
  });
});
