// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Agents } from "../Agents";
import { backend, cachedAs, renderScreen, resetAll } from "../../__tests__/harness";
import { filterStore } from "../../../lib/filterStore";
import { agentStyle } from "../../../lib/agents";

beforeEach(() => resetAll());

const agentRows = [
  { id: "claude-code", name: "Claude Code", logRoot: "~/.claude/projects", costUsd: 51.9, calls: 3460 },
  { id: "codex", name: "Codex CLI", logRoot: "~/.codex/sessions", costUsd: 4.1, calls: 332 },
];
const today = new Date();
const day = (back: number) => new Date(today.getFullYear(), today.getMonth(), today.getDate() - back, 12).getTime();
const point = (key: string, back: number, costUsd: number) => ({ ts: day(back), key, label: key, costUsd, calls: 1, outputTokens: 0 });
const row = (key: string, label: string, costUsd: number, calls: number, sessions: number, errors = 0) => ({ key, label, costUsd, calls, errors, cacheHit: 0.9, hasPrice: true, sessions, overheadTokens: 0 });

function setup() {
  return backend({
    list_agents: () => agentRows,
    get_breakdown: (a) => {
      const f = a.filter as { agents?: string[] };
      if (a.by === "model") return f.agents?.[0] === "codex" ? [row("gpt-5-codex", "gpt-5-codex", 4.1, 332, 6)] : [row("claude-opus-5-5", "claude-opus-5-5", 40, 2000, 40), row("claude-sonnet-5", "claude-sonnet-5", 11.9, 1460, 18)];
      return [];
    },
    get_dashboard_snapshot: (a) => {
      const agents = ((a.request as { filter: { agents?: string[] } }).filter.agents ?? ["claude-code", "codex"]).map((id) =>
        id === "codex" ? row("codex", "Codex CLI", 4.1, 332, 6, 33) : row("claude-code", "Claude Code", 51.9, 3460, 58, 0),
      );
      return { summary: { costUsd: agents.reduce((x, r) => x + r.costUsd, 0), unpricedModels: [] }, agents, models: [], daily: [], dailyByAgent: [point("claude-code", 2, 10), point("claude-code", 1, 30), point("claude-code", 0, 11.9)], dailyByModel: [], month: [], prev: null };
    },
  });
}

describe("Por agente", () => {
  it("reparto en una barra segmentada con el total y un tramo por agente", async () => {
    setup();
    renderScreen(Agents);
    const bar = await screen.findByRole("img", { name: "Reparto del gasto por agente" });
    expect(bar.closest("section")!.textContent).toContain("$56.00");
    const parts = [...bar.children] as HTMLElement[];
    expect(parts.map((e) => e.title)).toEqual(["Claude Code · $51.90", "Codex CLI · $4.10"]);
    expect(parts[1].style.width).toBe("7.32%");
    expect(parts[0].style.background).toBeTruthy();
  });

  it("sin gasto: ningún tramo en la barra y 0% del total en las tarjetas", async () => {
    backend({
      list_agents: () => agentRows,
      get_breakdown: () => [],
      get_dashboard_snapshot: () => ({ summary: { costUsd: 0, unpricedModels: [] }, agents: [row("codex", "Codex CLI", 0, 0, 0)], models: [], daily: [], dailyByAgent: [], dailyByModel: [], month: [], prev: null }),
    });
    renderScreen(Agents);
    const bar = await screen.findByRole("img", { name: "Reparto del gasto por agente" });
    expect(bar.children).toHaveLength(0);
    const card = (await screen.findByText("~/.codex/sessions")).closest(".agent-card")!;
    expect(card.querySelector(".agent-card-figure .muted")!.textContent).toBe("0% del total");
  });

  it("tarjeta con coste, «del total», minigráfico de gasto y rejilla de cuatro datos", async () => {
    setup();
    renderScreen(Agents);
    const card = (await screen.findByText("~/.codex/sessions")).closest(".agent-card")!;
    expect(card.querySelector(".agent-card-cost")!.textContent).toBe("$4.10");
    expect(card.textContent).toContain("7.3% del total");
    expect([...card.querySelectorAll("dt")].map((e) => e.textContent)).toEqual(["Llamadas", "Sesiones", "Acierto de caché", "Errores"]);
    expect(card.querySelector("svg.agent-spark")).toBeTruthy();
  });

  it("el minigráfico sigue el gasto diario del agente con su color", async () => {
    setup();
    renderScreen(Agents);
    const card = (await screen.findByText("~/.claude/projects")).closest(".agent-card")!;
    const [area, line] = [...card.querySelectorAll("svg.agent-spark path")];
    expect(line.getAttribute("stroke")).toBe(agentStyle("claude-code").color);
    expect(line.getAttribute("vector-effect")).toBe("non-scaling-stroke");
    const ys = line.getAttribute("d")!.split(/[ML]/).filter(Boolean).map((p) => Number(p.split(",")[1]));
    expect(ys.slice(-3)).toEqual([26.7, 4, 24.5]);
    expect(area.getAttribute("d")).toMatch(/^M0,40L.*Z$/);
  });

  it("comparativa con modelos por agente y fila de totales", async () => {
    setup();
    renderScreen(Agents);
    const table = (await screen.findByRole("heading", { name: "Comparativa" })).closest("section")!;
    expect(table.textContent).toContain("Mismas métricas, una fila por agente");
    const lastCell = (name: RegExp) => [...within(table).getByRole("rowheader", { name }).closest("tr")!.querySelectorAll("td")].at(-1)!.textContent;
    await waitFor(() => expect(lastCell(/Claude Code/)).toBe("Opus 5.5, Sonnet 5"));
    expect(lastCell(/Codex CLI/)).toBe("gpt-5-codex");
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
    expect(card.classList.contains("agent-card-off")).toBe(true);
    expect(card.querySelector("svg")).toBeNull();
    fireEvent.click(within(card as HTMLElement).getByRole("button", { name: "Incluir" }));
    expect(filterStore.get().hiddenAgents.has("codex")).toBe(false);
  });

  describe("caché con un dato de otra forma", () => {
    afterEach(() => vi.restoreAllMocks());

    const modelsCell = async (name: RegExp) => {
      const table = (await screen.findByRole("heading", { name: "Comparativa" })).closest("section")!;
      return () => [...within(table).getByRole("rowheader", { name }).closest("tr")!.querySelectorAll("td")].at(-1)!.textContent;
    };

    it("los recuentos guardados con la clave antigua no se leen como nombres", async () => {
      setup();
      cachedAs("models_per_agent", { "claude-code": 2, codex: 1 });
      renderScreen(Agents);
      const cell = await modelsCell(/Codex CLI/);
      await waitFor(() => expect(cell()).toBe("gpt-5-codex"));
    });

    it.each([
      ["un número", 2],
      ["null", null],
      ["un texto", "gpt-5-codex"],
    ])("la columna Modelos con %s en lugar de una lista muestra «…» sin romper", async (_, value) => {
      setup();
      cachedAs("model_names_per_agent", { "claude-code": value, codex: value });
      renderScreen(Agents);
      const cell = await modelsCell(/Codex CLI/);
      await waitFor(() => expect(cell()).toBe("…"));
    });
  });
});
