import { describe, expect, it } from "vitest";
import type { BreakdownRow, Summary } from "../api";
import { inline, markdownSummary, TOP_ROWS } from "../markdownSummary";

const summary = (patch: Partial<Summary> = {}): Summary => ({
  costUsd: 100, calls: 2000, sessions: 40, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0,
  cacheHit: 0.9, cacheSavingsUsd: 0, burnRateUsdH: 0, firstTs: 1, lastTs: 2, unpricedModels: [], ...patch,
});
const row = (label: string, costUsd: number): BreakdownRow => ({ key: label, label, costUsd, calls: 1, errors: 0, cacheHit: 0, hasPrice: true, sessions: 1, overheadTokens: 0 });
const base = { period: "6 dic 2026 – 12 dic 2026", scope: "Todos los agentes · Todos los proyectos", summary: summary(), prev: null, projects: [row("atlas", 75), row("zeus", 25)], models: [row("claude-opus-5-5", 100)] };

describe("markdownSummary", () => {
  it("periodo, ámbito, total y listas ordenadas por gasto con su porcentaje", () => {
    const md = markdownSummary({ ...base, projects: [row("zeus", 25), row("atlas", 75)] });
    expect(md).toContain("**Gasto en IA · 6 dic 2026 – 12 dic 2026**");
    expect(md).toContain("_Todos los agentes · Todos los proyectos_");
    expect(md).toContain("- **Gasto total:** $100.00");
    expect(md).toContain("**Proyectos de más gasto**\n1. atlas — $75.00 (75%)\n2. zeus — $25.00 (25%)");
    expect(md).toContain("**Modelos de más gasto**\n1. Opus 5.5 — $100.00 (100%)");
    expect(md).not.toContain("$100.00\\*");
  });

  it("sin encabezados ni tablas, que no se ven en Slack ni en un correo", () => {
    const md = markdownSummary(base);
    expect(md).not.toMatch(/^#/m);
    expect(md).not.toMatch(/^\|/m);
  });

  it("variación frente al periodo anterior solo si hay base comparable", () => {
    const withPrev = markdownSummary({ ...base, prev: summary({ costUsd: 80 }), days: 7 });
    expect(withPrev).toContain("$100.00 (+25.0% vs 7 días anteriores)");
    expect(markdownSummary({ ...base, prev: summary({ costUsd: 0 }), days: 7 })).not.toContain("vs ");
    expect(markdownSummary({ ...base, prev: null, days: 7 })).not.toContain("vs ");
    expect(markdownSummary({ ...base, prev: summary({ costUsd: 80 }), days: 1 })).toContain("vs ayer");
  });

  it("avisa de que el total es parcial con un asterisco escapado (no una lista)", () => {
    const md = markdownSummary({ ...base, summary: summary({ unpricedModels: ["foo_bar"] }) });
    expect(md).toContain("**Gasto total:** $100.00\\*");
    expect(md).toContain("\n\\* Total parcial: no incluye las llamadas de modelos sin precio conocido (foo\\_bar).");
  });

  it("muestra los 5 primeros y agrupa el resto; omite lo que no cuesta", () => {
    const projects = [...Array.from({ length: 7 }, (_, i) => row(`p${i}`, 10 + i)), row("gratis", 0)];
    const md = markdownSummary({ ...base, projects });
    expect(md.match(/^\d\. p\d /gm)).toHaveLength(TOP_ROWS);
    expect(md).toContain("6. Resto (2) — $21.00");
    expect(md).not.toContain("gratis");
  });

  it("sin filas no pinta la sección; con total cero no hay porcentaje", () => {
    const md = markdownSummary({ ...base, projects: [], models: [] });
    expect(md).not.toContain("más gasto");
    expect(markdownSummary({ ...base, summary: summary({ costUsd: 0 }), projects: [row("a", 1)] })).toContain("1. a — $1.00\n");
  });

  it("escapa lo que daría formato y los saltos de línea de los nombres", () => {
    expect(inline("a|b\\c\nd *e* _f_ [g](h) <i> #j `k`")).toBe("a\\|b\\\\c d \\*e\\* \\_f\\_ \\[g\\](h) \\<i\\> \\#j \\`k\\`");
    expect(markdownSummary({ ...base, projects: [row("x_y\nz", 1)] })).toContain("1. x\\_y z — $1.00");
  });

  it("escapa la virgulilla, que tacha en GitHub y en Slack", () => {
    expect(inline("~a~")).toBe("\\~a\\~");
  });
});
