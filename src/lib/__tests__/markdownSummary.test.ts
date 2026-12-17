import { describe, expect, it } from "vitest";
import type { BreakdownRow, Summary } from "../api";
import { cell, markdownSummary, TOP_ROWS } from "../markdownSummary";

const summary = (patch: Partial<Summary> = {}): Summary => ({
  costUsd: 100, calls: 2000, sessions: 40, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0,
  cacheHit: 0.9, cacheSavingsUsd: 0, burnRateUsdH: 0, firstTs: 1, lastTs: 2, unpricedModels: [], ...patch,
});
const row = (label: string, costUsd: number): BreakdownRow => ({ key: label, label, costUsd, calls: 1, errors: 0, cacheHit: 0, hasPrice: true, sessions: 1, overheadTokens: 0 });
const base = { period: "6 dic 2026 – 12 dic 2026", scope: "Todos los agentes · Todos los proyectos", summary: summary(), prev: null, projects: [row("atlas", 75), row("zeus", 25)], models: [row("claude-opus-5-5", 100)] };

describe("markdownSummary", () => {
  it("periodo, ámbito, total, listas ordenadas por gasto con su porcentaje", () => {
    const md = markdownSummary({ ...base, projects: [row("zeus", 25), row("atlas", 75)] });
    expect(md).toContain("## Gasto en IA · 6 dic 2026 – 12 dic 2026");
    expect(md).toContain("_Todos los agentes · Todos los proyectos_");
    expect(md).toContain("- **Gasto total:** $100.00");
    expect(md.indexOf("| atlas | $75.00 | 75%")).toBeGreaterThan(-1);
    expect(md.indexOf("| atlas")).toBeLessThan(md.indexOf("| zeus"));
    expect(md).toContain("| Opus 5.5 | $100.00 |");
    expect(md).not.toContain("$100.00*");
  });

  it("variación frente al periodo anterior solo si hay base comparable", () => {
    const withPrev = markdownSummary({ ...base, prev: summary({ costUsd: 80 }), days: 7 });
    expect(withPrev).toContain("$100.00 (+25.0% vs 7 días anteriores)");
    expect(markdownSummary({ ...base, prev: summary({ costUsd: 0 }), days: 7 })).not.toContain("vs ");
    expect(markdownSummary({ ...base, prev: null, days: 7 })).not.toContain("vs ");
    expect(markdownSummary({ ...base, prev: summary({ costUsd: 80 }), days: 1 })).toContain("vs ayer");
  });

  it("avisa de que el total es parcial si hay modelos sin precio", () => {
    const md = markdownSummary({ ...base, summary: summary({ unpricedModels: ["foo|bar"] }) });
    expect(md).toContain("**Gasto total:** $100.00*");
    expect(md).toContain("> * Total parcial: no incluye las llamadas de modelos sin precio conocido (foo\\|bar).");
  });

  it("muestra los 5 primeros y agrupa el resto; omite lo que no cuesta", () => {
    const projects = [...Array.from({ length: 7 }, (_, i) => row(`p${i}`, 10 + i)), row("gratis", 0)];
    const md = markdownSummary({ ...base, projects });
    expect(md.match(/^\| p\d /gm)).toHaveLength(TOP_ROWS);
    expect(md).toContain("| Resto (2) | $21.00 |");
    expect(md).not.toContain("gratis");
  });

  it("sin filas no pinta la sección; con total cero el porcentaje es «—»", () => {
    const md = markdownSummary({ ...base, projects: [], models: [] });
    expect(md).not.toContain("###");
    expect(markdownSummary({ ...base, summary: summary({ costUsd: 0 }), projects: [row("a", 1)] })).toContain("| a | $1.00 | — |");
  });

  it("escapa barras y saltos de línea de los nombres", () => {
    expect(cell("a|b\\c\nd")).toBe("a\\|b\\\\c d");
    expect(markdownSummary({ ...base, projects: [row("x|y\nz", 1)] })).toContain("| x\\|y z |");
  });
});
