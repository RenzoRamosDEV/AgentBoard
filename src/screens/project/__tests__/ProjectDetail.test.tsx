// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { ProjectDetail, ToolsTable } from "../ProjectDetail";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";

beforeEach(() => resetAll());

const D = (d: number) => new Date(2026, 11, d).getTime();
const summary = {
  key: "/w/agentboard",
  projectId: 1,
  name: "agentboard",
  path: "/w/agentboard",
  agents: [
    { id: "claude-code", name: "Claude Code" },
    { id: "codex", name: "Codex" },
  ],
  branches: ["main", "dev", "fix/x"],
  model: "claude-opus-5-5",
  sessions: 60,
  activeMs: 5 * 3_600_000,
  turns: 120,
  compactions: 4,
  toolCalls: 300,
  toolErrors: 25,
  subagentCalls: 0,
  costUsd: 42.5,
  calls: 900,
  cacheHit: 0.9,
  hasPrice: true,
  firstTs: D(1),
  lastTs: D(5),
};
const br = (key: string, costUsd: number) => ({ key, label: key, costUsd, calls: 1, errors: 0, cacheHit: 0, hasPrice: true, sessions: 1, overheadTokens: 0 });
const session = (i: number) => ({ id: `s${i}`, agentId: "claude-code", agentName: "Claude Code", projectId: 1, project: "agentboard", branch: "main", startedAt: D(5) - i * 3_600_000, endedAt: D(5), model: "claude-opus-5-5", costUsd: i, calls: 1, cacheHit: 0, inputTokens: 0, outputTokens: 0, hasPrice: true, turns: 3, compactions: 0, toolCalls: 0, toolErrors: 0, subagentCalls: 0, isSubagent: false, projectKey: "/w/agentboard" });

function setup() {
  return backend({
    get_project_detail: () => ({
      project: summary,
      daily: [
        { ts: D(3), costUsd: 10, calls: 1, sessions: 1, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0 },
        { ts: D(4), costUsd: 20, calls: 1, sessions: 1, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0 },
      ],
      activities: [{ key: "coding", costUsd: 30, turns: 10, editTurns: 8, oneShot: 0.9 }],
      models: [br("claude-opus-5-5", 40)],
      branches: [br("main", 30), br("dev", 12.5)],
      tools: [
        { tool: "Bash", calls: 100, errors: 18, p50Ms: null, p95Ms: null },
        { tool: "Read", calls: 200, errors: 2, p50Ms: null, p95Ms: null },
      ],
      sessionsWithCompactions: 2,
    }),
    list_sessions: (a) => {
      const page = a.page as { offset: number };
      return { rows: Array.from({ length: 25 }, (_, i) => session(page.offset + i + 1)), total: 60, offset: page.offset };
    },
  });
}

describe("Detalle de proyecto", () => {
  it("cabecera con ruta, ramas y agentes, y los seis KPI", async () => {
    setup();
    renderScreen(ProjectDetail, { projectKey: "/w/agentboard" });
    expect(await screen.findByRole("heading", { level: 1, name: "agentboard" })).toBeTruthy();
    expect(screen.getByText("/w/agentboard", { selector: ".mono" })).toBeTruthy();
    expect(screen.getByText("main · 3 ramas")).toBeTruthy();
    const labels = [...document.querySelectorAll(".kpi-label")].map((x) => x.textContent);
    expect(labels).toEqual(["Coste · 30 días", "Sesiones", "Tiempo activo", "Turnos", "Compactaciones", "Errores de herramientas"]);
    expect(screen.getByText("Máx. $20.00 · media $1.00")).toBeTruthy();
  });

  it("herramientas con tasa > 10 % en color de error", async () => {
    setup();
    renderScreen(ProjectDetail, { projectKey: "/w/agentboard" });
    const card = (await screen.findByRole("heading", { name: "Herramientas más usadas" })).closest("section")!;
    const bash = within(card).getByRole("rowheader", { name: "Bash" }).closest("tr")!;
    expect(bash.querySelector(".text-error")!.textContent).toBe("18.0%");
    const read = within(card).getByRole("rowheader", { name: "Read" }).closest("tr")!;
    expect(read.querySelector(".text-error")).toBeNull();
    const bar = (tr: Element) => tr.querySelector<HTMLElement>(".meter > span")!.style.width;
    expect([bar(read), bar(bash)]).toEqual(["100%", "50%"]);
  });

  it("sesiones paginadas y ordenadas en el servidor; clic abre la sesión", async () => {
    const calls = setup();
    const { nav } = renderScreen(ProjectDetail, { projectKey: "/w/agentboard" });
    const card = (await screen.findByRole("heading", { name: "Sesiones" })).closest("section")!;
    await within(card).findByText("1–25 de 60");
    const req = () => calls.filter((c) => c.cmd === "list_sessions").at(-1)!.args;
    expect(req()).toMatchObject({ projectKey: "/w/agentboard", page: { limit: 25, offset: 0, sort: "started", desc: true } });
    fireEvent.click(within(card).getByRole("button", { name: "Página siguiente" }));
    await waitFor(() => expect(req()).toMatchObject({ page: { offset: 25 } }));
    fireEvent.click(within(card).getByRole("button", { name: /Coste/ }));
    await waitFor(() => expect(req()).toMatchObject({ page: { offset: 0, sort: "cost", desc: true } }));
    fireEvent.click((await within(card).findAllByRole("rowheader"))[0].closest("tr")!);
    expect(nav.openSession).toHaveBeenCalledWith("s1");
  });

  it("la barra de llamadas se mide contra la herramienta más usada", () => {
    const { container } = render(<ToolsTable tools={[{ tool: "Edit", calls: 7, errors: 0, p50Ms: null, p95Ms: null }]} />);
    expect(container.querySelector<HTMLElement>(".meter > span")!.style.width).toBe("100%");
  });
});
