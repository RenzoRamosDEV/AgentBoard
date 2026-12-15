// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { screen, within } from "@testing-library/react";
import { Activity, weekStart } from "../Activity";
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
  activityDaily: [
    { ts: D(1), activity: "coding", costUsd: 10, turns: 1 },
    { ts: D(2), activity: "coding", costUsd: 5, turns: 1 },
    { ts: D(3), activity: "exploration", costUsd: 5, turns: 1 },
  ],
  agents: [],
  models: [],
  daily: [],
  dailyByAgent: [],
  dailyByModel: [],
  month: [],
  prev: null,
});

describe("weekStart", () => {
  it("lunes de la semana local", () => {
    expect(weekStart(D(3))).toBe(D(30, 10));
    expect(weekStart(D(7))).toBe(D(7));
    expect(weekStart(D(13))).toBe(D(7));
  });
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

  it("mapa de calor por día con niveles", async () => {
    filterStore.setPeriod({ kind: "custom", from: D(1), to: D(4) });
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Activity);
    const heat = await screen.findByRole("img", { name: "Actividad por día" });
    const levels = [...within(heat).getAllByTitle(/.+/)].map((c) => c.getAttribute("data-level"));
    expect(levels).toEqual(["4", "3", "0", "0", "0", "3"]);
    expect([...heat.querySelectorAll(".heat-ticks span")].map((s) => s.textContent)).toEqual(["dic"]);
  });

  it("por día marca los lunes con su número", async () => {
    filterStore.setPeriod({ kind: "custom", from: D(1), to: D(10) });
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Activity);
    const heat = await screen.findByRole("img", { name: "Actividad por día" });
    expect([...heat.querySelectorAll(".heat-ticks span")].map((s) => s.textContent)).toEqual(["dic", "7"]);
  });

  it("por semana con Todo", async () => {
    filterStore.setPeriod({ kind: "all" });
    backend({ get_dashboard_snapshot: snapshot });
    renderScreen(Activity);
    const heat = await screen.findByRole("img", { name: "Actividad por semana" });
    expect(heat.querySelectorAll(".heat-row")[0].querySelectorAll(".heat-cell")).toHaveLength(2);
    expect([...heat.querySelectorAll(".heat-ticks span")].map((s) => s.textContent)).toEqual(["dic"]);
  });
});
