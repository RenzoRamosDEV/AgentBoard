/** Monograma y color de marca de cada agente, y su orden al apilar series. */

const KNOWN: Record<string, { mono: string; color: string }> = {
  "claude-code": { mono: "CC", color: "var(--agent-claude-code)" },
  codex: { mono: "CX", color: "var(--agent-codex)" },
  copilot: { mono: "CP", color: "var(--agent-copilot)" },
  gemini: { mono: "GM", color: "var(--agent-gemini)" },
  opencode: { mono: "OC", color: "var(--agent-opencode)" },
  cursor: { mono: "CR", color: "var(--agent-cursor)" },
  "muse-code": { mono: "MC", color: "var(--agent-muse-code)" },
};

export const agentStyle = (id: string) => KNOWN[id] ?? { mono: id.slice(0, 2).toUpperCase(), color: "var(--agent-unknown)" };

/** De abajo arriba en las barras apiladas; los demás agentes van después, por id. */
export const STACK_ORDER = ["claude-code", "codex", "copilot", "gemini", "opencode"];

const rank = (id: string) => {
  const i = STACK_ORDER.indexOf(id);
  return i < 0 ? STACK_ORDER.length : i;
};

export const byStackOrder = (a: string, b: string) => rank(a) - rank(b) || a.localeCompare(b);
