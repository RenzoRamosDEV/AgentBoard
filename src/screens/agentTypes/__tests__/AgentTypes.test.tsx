// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { screen } from "@testing-library/react";
import { AgentTypes } from "../AgentTypes";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import { br, snapshotWith } from "../../__tests__/snapshot";

beforeEach(() => resetAll());

describe("Tipos de agente", () => {
  it("principal y subagentes con %, el más caro, barra con tramo gris y desglose", async () => {
    backend({
      get_dashboard_snapshot: snapshotWith({
        agents: [{ ...br("claude-code", 1, 0, 100), label: "Claude Code" }],
        agentTypes: [
          { ...br("claude-code:Explore", 1, 0, 20), label: "Explore", agent: "claude-code" },
          { ...br("claude-code:review", 1, 0, 10), label: "review", agent: "claude-code" },
        ],
      }),
    });
    renderScreen(AgentTypes);
    const kpi = async (label: string) => (await screen.findByText(label, { selector: ".kpi-label" })).closest(".kpi")!;
    expect((await kpi("Conversación principal")).textContent).toContain("$70.00");
    expect((await kpi("Conversación principal")).textContent).toContain("70.0%");
    expect((await kpi("Subagentes")).textContent).toContain("$30.00");
    expect((await kpi("Tipo de subagente más caro")).textContent).toContain("Explore");
    const segs = [...document.querySelectorAll(".split-bar .split-seg")] as HTMLElement[];
    expect(segs.map((s) => s.style.width)).toEqual(["70%", "20%", "10%"]);
    expect(segs[0].style.background).toContain("--chart-neutral");
    expect(screen.getByRole("rowheader", { name: "Explore" }).closest("tr")!.textContent).toContain("20.0%");
    const bar = (name: string) => screen.getByRole("rowheader", { name }).closest("tr")!.querySelector<HTMLElement>(".meter > span")!.style.width;
    expect([bar("Explore"), bar("review")]).toEqual(["100%", "50%"]);
  });

  it("la barra del desglose se mide contra el tipo más caro", async () => {
    backend({
      get_dashboard_snapshot: snapshotWith({
        agents: [{ ...br("codex", 1, 0, 50), label: "Codex" }],
        agentTypes: [{ ...br("codex:plan", 1, 0, 8), label: "plan", agent: "codex" }],
      }),
    });
    renderScreen(AgentTypes);
    const row = (await screen.findByRole("rowheader", { name: "plan" })).closest("tr")!;
    expect(row.querySelector<HTMLElement>(".meter > span")!.style.width).toBe("100%");
  });

  it("sin subagentes", async () => {
    backend({ get_dashboard_snapshot: snapshotWith({ agentTypes: [] }) });
    renderScreen(AgentTypes);
    expect(await screen.findByText("Sin subagentes en el periodo")).toBeTruthy();
  });
});
