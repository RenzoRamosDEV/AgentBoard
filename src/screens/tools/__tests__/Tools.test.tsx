// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { Tools } from "../Tools";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import { br, snapshotWith } from "../../__tests__/snapshot";

beforeEach(() => resetAll());

const tools = [br("Bash", 100, 18), br("Read", 300, 3), br("Edit", 100, 0)];

function setup() {
  return backend({
    get_dashboard_snapshot: snapshotWith({ tools, summary: { costUsd: 10, sessions: 10, unpricedModels: [] } }),
    list_agents: () => [
      { id: "claude-code", name: "Claude Code", logRoot: "", costUsd: 1, calls: 1 },
      { id: "codex", name: "Codex", logRoot: "", costUsd: 1, calls: 1 },
    ],
    get_agent_groups: () => ({ "claude-code": ["Bash", "Read", "Edit"], codex: ["Bash"] }),
  });
}

describe("Herramientas", () => {
  it("KPIs: llamadas con media por sesión, errores con %, distintas y por encima del 10 %", async () => {
    setup();
    renderScreen(Tools);
    const kpi = async (label: string) => (await screen.findByText(label, { selector: ".kpi-label" })).closest(".kpi")!;
    expect((await kpi("Llamadas")).textContent).toContain("500");
    expect((await kpi("Llamadas")).textContent).toContain("50.0 por sesión");
    expect((await kpi("Errores")).textContent).toContain("4.2%");
    expect((await kpi("Herramientas distintas")).querySelector(".kpi-value")!.textContent).toBe("3");
    expect((await kpi("Por encima del 10 % de error")).querySelector(".kpi-value")!.textContent).toBe("1");
  });

  it("tasa > 10 % en color de error, barra correctas/errores y agentes por herramienta", async () => {
    const calls = setup();
    renderScreen(Tools);
    const bash = (await screen.findByRole("rowheader", { name: "Bash" })).closest("tr")!;
    expect(bash.querySelector(".text-error")!.textContent).toBe("18.0%");
    expect((bash.querySelector(".rate-err") as HTMLElement).style.width).toBe("18%");
    await waitFor(() => expect(within(bash).getAllByTitle(/Claude Code|Codex/)).toHaveLength(2));
    const edit = screen.getByRole("rowheader", { name: "Edit" }).closest("tr")!;
    await waitFor(() => expect(within(edit).getAllByTitle(/Claude Code|Codex/)).toHaveLength(1));
    expect(calls.filter((c) => c.cmd === "get_agent_groups").map((c) => c.args.group)).toEqual(["tool"]);
  });
});
