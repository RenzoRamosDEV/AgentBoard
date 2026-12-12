// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Agents } from "../Agents";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import { filterStore } from "../../../lib/filterStore";

beforeEach(() => resetAll());

const agentRows = [
  { id: "claude-code", name: "Claude Code", logRoot: "~/.claude/projects", costUsd: 51.9, calls: 3460 },
  { id: "codex", name: "Codex CLI", logRoot: "~/.codex/sessions", costUsd: 4.1, calls: 332 },
];
const row = (key: string, label: string, costUsd: number, calls: number, sessions: number, errors = 0) => ({ key, label, costUsd, calls, errors, cacheHit: 0.9, hasPrice: true, sessions, overheadTokens: 0 });

function setup() {
  return backend({
    list_agents: () => agentRows,
    get_breakdown: (a) => {
      const f = a.filter as { agents?: string[] };
      if (a.by === "model") return f.agents?.[0] === "codex" ? [row("gpt-5-codex", "gpt-5-codex", 4.1, 332, 6)] : [row("claude-opus-5-5", "o", 40, 2000, 40), row("claude-sonnet-5", "s", 11.9, 1460, 18)];
      return [];
    },
    get_dashboard_snapshot: (a) => {
      const agents = ((a.request as { filter: { agents?: string[] } }).filter.agents ?? ["claude-code", "codex"]).map((id) =>
        id === "codex" ? row("codex", "Codex CLI", 4.1, 332, 6, 33) : row("claude-code", "Claude Code", 51.9, 3460, 58, 0),
      );
      return { summary: { costUsd: agents.reduce((x, r) => x + r.costUsd, 0), unpricedModels: [] }, agents, models: [], daily: [], dailyByAgent: [], dailyByModel: [], month: [], prev: null };
    },
  });
}

describe("Por agente", () => {
  it("reparto con total y una tarjeta por agente con su carpeta de logs", async () => {
    setup();
    renderScreen(Agents);
    expect(await screen.findByRole("heading", { name: "Reparto del gasto $56.00" })).toBeTruthy();
    const card = (await screen.findByText("~/.codex/sessions")).closest(".agent-card")!;
    expect(card.textContent).toContain("$4.10");
    expect(card.textContent).toContain("7.3%");
  });

  it("comparativa con modelos por agente y fila de totales", async () => {
    setup();
    renderScreen(Agents);
    const table = (await screen.findByRole("heading", { name: "Comparativa" })).closest("section")!;
    const lastCell = (name: RegExp) => [...within(table).getByRole("rowheader", { name }).closest("tr")!.querySelectorAll("td")].at(-1)!.textContent;
    await waitFor(() => expect(lastCell(/Claude Code/)).toBe("2"));
    expect(lastCell(/Codex CLI/)).toBe("1");
    const codex = within(table).getByRole("rowheader", { name: /Codex CLI/ }).closest("tr")!;
    expect(codex.textContent).toContain("$0.68");
    expect(codex.textContent).toContain("9.9%");
    const foot = table.querySelector("tfoot")!;
    expect(foot.textContent).toContain("Total");
    expect(foot.textContent).toContain("$56.00");
  });

  it("agente excluido por el filtro con «Incluir»", async () => {
    setup();
    filterStore.toggleAgent("codex");
    renderScreen(Agents);
    const card = (await screen.findByText("~/.codex/sessions")).closest(".agent-card")!;
    expect(card.textContent).toContain("Excluido por el filtro de agentes");
    fireEvent.click(within(card as HTMLElement).getByRole("button", { name: "Incluir" }));
    expect(filterStore.get().hiddenAgents.has("codex")).toBe(false);
  });
});
