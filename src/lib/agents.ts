/** Monograma y color categórico de cada agente, y su orden al apilar series. */

const KNOWN: Record<string, { mono: string; color: string }> = {
  "claude-code": { mono: "CC", color: "var(--cat-1)" },
  codex: { mono: "CX", color: "var(--cat-2)" },
  copilot: { mono: "CP", color: "var(--cat-3)" },
  gemini: { mono: "GM", color: "var(--cat-4)" },
  opencode: { mono: "OC", color: "var(--cat-5)" },
  cursor: { mono: "CR", color: "var(--cat-6)" },
};

export const agentStyle = (id: string) => KNOWN[id] ?? { mono: id.slice(0, 2).toUpperCase(), color: "var(--cat-7)" };

/** De abajo arriba en las barras apiladas; los demás agentes van después, por id. */
export const STACK_ORDER = ["claude-code", "codex", "copilot", "gemini", "opencode"];

const rank = (id: string) => {
  const i = STACK_ORDER.indexOf(id);
  return i < 0 ? STACK_ORDER.length : i;
};

export const byStackOrder = (a: string, b: string) => rank(a) - rank(b) || a.localeCompare(b);
