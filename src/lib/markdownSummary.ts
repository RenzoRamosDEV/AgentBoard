import type { BreakdownRow, Summary } from "./api";
import { signedDelta } from "./delta";
import { fmt, modelName } from "./format";
import { t } from "./i18n";

/** Filas de cada lista del resumen. */
export const TOP_ROWS = 5;

export interface MarkdownInput {
  /** Texto del periodo («6 dic 2026 – 12 dic 2026») y del ámbito del filtro. */
  period: string;
  scope: string;
  summary: Summary;
  /** Resumen del periodo anterior del mismo largo, si hay comparación. */
  prev: Summary | null;
  /** Días del periodo, para nombrar la comparación («vs 7 días anteriores»). */
  days?: number;
  projects: BreakdownRow[];
  models: BreakdownRow[];
}

/**
 * Nombre en una línea de Markdown: sin saltos de línea y con los caracteres que darían formato
 * (`*`, `_`, `~`, `` ` ``, `[`, `]`, `<`, `>`, `#`, `|`, `\`) escapados.
 */
export const inline = (text: string) => text.replace(/\s*[\r\n]+\s*/g, " ").replace(/[\\`*_~[\]<>#|]/g, "\\$&");

/**
 * Lista numerada con los primeros por gasto y, si hay más, una línea «Resto (n)». Listas y no
 * tablas: se leen bien también donde no se interpreta Markdown (Slack, un correo).
 */
function ranking(rows: { name: string; cost: number }[], total: number): string[] {
  if (!rows.length) return [];
  const top = rows.slice(0, TOP_ROWS);
  const restCost = rows.slice(TOP_ROWS).reduce((a, r) => a + r.cost, 0);
  const share = (cost: number) => (total > 0 ? ` (${fmt.pct(cost / total)})` : "");
  const line = (n: number, name: string, cost: number) => `${n}. ${name} — ${fmt.usd(cost)}${share(cost)}`;
  return [
    ...top.map((r, i) => line(i + 1, inline(r.name), r.cost)),
    ...(rows.length > TOP_ROWS ? [line(TOP_ROWS + 1, `${t("Resto")} (${rows.length - TOP_ROWS})`, restCost)] : []),
    "",
  ];
}

/**
 * Resumen del filtro activo en Markdown, listo para pegar en Slack, GitHub o un correo: sin
 * encabezados ni tablas, que donde no se interpreta Markdown se verían como símbolos sueltos.
 */
export function markdownSummary({ period, scope, summary, prev, days, projects, models }: MarkdownInput): string {
  const partial = summary.unpricedModels.length > 0;
  const delta = prev && days ? signedDelta(summary.costUsd, prev.costUsd, false) : null;
  const versus = delta && days ? ` (${delta.text} ${days === 1 ? t("vs ayer") : t("vs {n} días anteriores", { n: days })})` : "";
  const byCost = (rows: BreakdownRow[], label: (r: BreakdownRow) => string) =>
    rows
      .filter((r) => r.costUsd > 0)
      .sort((a, b) => b.costUsd - a.costUsd)
      .map((r) => ({ name: label(r), cost: r.costUsd }));
  const total = summary.costUsd;
  const lines = [
    `**${t("Gasto en IA")} · ${period}**`,
    "",
    `_${scope}_`,
    "",
    `- **${t("Gasto total")}:** ${fmt.usd(total)}${partial ? "\\*" : ""}${versus}`,
    `- **${t("Sesiones")}:** ${fmt.int(summary.sessions)} · **${t("Llamadas al modelo")}:** ${fmt.int(summary.calls)}`,
    `- **${t("Acierto de caché")}:** ${fmt.pct(summary.cacheHit)}`,
    "",
  ];
  const projectRows = ranking(byCost(projects, (r) => r.label), total);
  if (projectRows.length) lines.push(`**${t("Proyectos de más gasto")}**`, ...projectRows);
  const modelRows = ranking(byCost(models, (r) => modelName(r.label)), total);
  if (modelRows.length) lines.push(`**${t("Modelos de más gasto")}**`, ...modelRows);
  if (partial) lines.push(`\\* ${t("Total parcial: no incluye las llamadas de modelos sin precio conocido")} (${summary.unpricedModels.map((m) => inline(modelName(m))).join(", ")}).`, "");
  lines.push(`_${t("Generado con AgentBoard")}_`);
  return lines.join("\n");
}
