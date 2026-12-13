// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { Mcp } from "../Mcp";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import { br, snapshotWith } from "../../__tests__/snapshot";

beforeEach(() => resetAll());

describe("Servidores MCP", () => {
  it("KPIs, metadatos y tabla que despliega las herramientas del servidor", async () => {
    backend({
      get_dashboard_snapshot: snapshotWith({
        mcp: [br("github", 30, 3, 1.5, { overheadTokens: 4000, sessions: 4 }), br("figma", 10, 0, 0.5, { overheadTokens: 2000, sessions: 2 })],
        tools: [br("mcp__github__create_issue", 20), br("mcp__github__list_prs", 10), br("mcp__figma__get", 10), br("Bash", 100)],
        agents: [br("claude-code", 1), br("codex", 1)],
      }),
    });
    renderScreen(Mcp);
    expect(await screen.findByText("2 servidores · 2 agentes")).toBeTruthy();
    const kpi = (label: string) => screen.getByText(label, { selector: ".kpi-label" }).closest(".kpi")!;
    expect(kpi("Llamadas MCP").textContent).toContain("40");
    expect(kpi("Llamadas MCP").textContent).toContain("3 errores");
    expect(kpi("Coste asociado").textContent).toContain("$2.00");
    expect(kpi("Sobrecarga de contexto").querySelector(".kpi-value")!.textContent).toBe("6 k");
    expect(kpi("Coste de la sobrecarga").querySelector(".kpi-value")!.textContent).toBe("—");
    const github = screen.getByRole("rowheader", { name: "github" }).closest("tr")!;
    fireEvent.click(within(github).getByRole("button", { name: "Desplegar" }));
    const detail = github.nextElementSibling as HTMLElement;
    expect(detail.textContent).toContain("mcp__github__create_issue");
    expect(detail.textContent).toContain("20");
    expect(detail.textContent).not.toContain("figma");
    expect([...detail.querySelectorAll<HTMLElement>(".meter > span")].map((e) => e.style.width)).toEqual(["100%", "50%"]);
    const figma = screen.getByRole("rowheader", { name: "figma" }).closest("tr")!;
    fireEvent.click(within(figma).getByRole("button", { name: "Desplegar" }));
    expect((figma.nextElementSibling as HTMLElement).querySelector<HTMLElement>(".meter > span")!.style.width).toBe("100%");
  });
});
