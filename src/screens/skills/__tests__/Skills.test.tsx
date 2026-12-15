// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { screen, within } from "@testing-library/react";
import { Skills } from "../Skills";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import { br, snapshotWith } from "../../__tests__/snapshot";

beforeEach(() => resetAll());

describe("Skills y subagentes", () => {
  it("separa por tipo, KPIs con % del gasto y ordena por invocaciones", async () => {
    backend({
      get_dashboard_snapshot: snapshotWith({
        summary: { costUsd: 100, sessions: 1, unpricedModels: [] },
        skills: [br("pdf", 3, 0, 2, { kind: "skill", sessions: 2 }), br("dataviz", 5, 0, 3, { kind: "skill" }), br("Explore", 4, 1, 20, { kind: "subagent" })],
      }),
    });
    renderScreen(Skills);
    const skills = (await screen.findByRole("heading", { name: "Skills" })).closest("section")!;
    const subs = screen.getByRole("heading", { name: "Subagentes" }).closest("section")!;
    expect(within(skills).getAllByRole("rowheader").map((r) => r.textContent)).toEqual(["dataviz", "pdf"]);
    expect(within(subs).getAllByRole("rowheader").map((r) => r.textContent)).toEqual(["Explore"]);
    expect(within(skills).getByRole("rowheader", { name: "pdf" }).closest("tr")!.textContent).toContain("2");
    const bar = (table: HTMLElement, name: string) => within(table).getByRole("rowheader", { name }).querySelector<HTMLElement>(".meter > span")!.style.width;
    expect([bar(skills, "dataviz"), bar(skills, "pdf"), bar(subs, "Explore")]).toEqual(["100%", "60%", "100%"]);
    expect(within(skills).getByRole("rowheader", { name: "pdf" }).querySelector<HTMLElement>(".meter")!.style.height).toBe("3px");
    const kpi = (label: string) => screen.getByText(label, { selector: ".kpi-label" }).closest(".kpi")!;
    expect(kpi("Invocaciones de skills").querySelector(".kpi-value")!.textContent).toBe("8");
    expect(kpi("Coste en skills").textContent).toContain("5.0% del gasto");
    expect(kpi("Subagentes lanzados").querySelector(".kpi-value")!.textContent).toBe("4");
    expect(kpi("Coste en subagentes").textContent).toContain("20.0% del gasto");
  });
});
