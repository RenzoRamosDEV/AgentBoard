// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { screen } from "@testing-library/react";
import { Activity } from "../Activity";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import { filterStore } from "../../../lib/filterStore";

beforeEach(() => {
  resetAll();
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 11, 12, 10));
});
afterEach(() => vi.useRealTimers());

const D = (d: number, m = 11) => new Date(2026, m, d).getTime();
const snapshot = () => ({
  summary: { costUsd: 20, unpricedModels: [] },
  activity: {
    activities: [
      { key: "coding", costUsd: 15, turns: 30, editTurns: 25, oneShot: 0.8 },
      { key: "exploration", costUsd: 5, turns: 10, editTurns: 0, oneShot: null },
    ],
    models: [],
  },
  agents: [],
  models: [],
  daily: [],
  dailyByAgent: [],
  dailyByModel: [],
  month: [],
  prev: null,
});

describe("Por actividad", () => {
  it("tabla con coste y porcentaje, coste por turno y acierto", async () => {
    filterStore.setPeriod({ kind: "custom", from: D(1), to: D(4) });
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Activity);
    const row = (await screen.findByRole("rowheader", { name: /Coding|Programación/ })).closest("tr")!;
    expect(row.textContent).toContain("$15.00");
    expect(row.textContent).toContain("75.0%");
    expect(row.textContent).toContain("$0.50");
    expect(row.textContent).toContain("80.0%");
    const explo = screen.getAllByRole("rowheader")[1].closest("tr")!;
    expect([...explo.querySelectorAll("td")].at(-1)!.textContent).toBe("—");
  });

  it.each([
    ["por día", { kind: "custom" as const, from: D(1), to: D(4) }],
    ["por semana", { kind: "all" as const }],
  ])("no muestra el mapa de calor (%s), solo la tabla de actividades", async (_, period) => {
    filterStore.setPeriod(period);
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Activity);
    expect(await screen.findByRole("heading", { name: "Actividades" })).toBeTruthy();
    expect(screen.getAllByRole("rowheader")).toHaveLength(2);
    expect(screen.queryByRole("img", { name: /Actividad por (día|semana)/ })).toBeNull();
    expect(document.querySelector(".heatmap")).toBeNull();
  });

  it("pide solo el apartado de actividad, no la serie diaria", async () => {
    filterStore.setPeriod({ kind: "custom", from: D(1), to: D(4) });
    const calls = backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Activity);
    await screen.findByRole("heading", { name: "Actividades" });
    const sections = calls
      .filter((c) => c.cmd === "get_dashboard_snapshot")
      .flatMap((c) => (c.args.request as { sections: string[] }).sections);
    expect(sections).toContain("activity");
    expect(sections).not.toContain("activityDaily");
  });
});
