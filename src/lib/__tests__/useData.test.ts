import { describe, expect, it, vi } from "vitest";
import { dashboardKey, loadDashboard, type DashboardSection } from "../useData";
import type { Filter } from "../api";

const snapshot = (withPrev: boolean) => ({
  summary: { costUsd: 1 },
  agents: [],
  daily: [],
  hourly: [],
  dailyByAgent: [],
  dailyByModel: [],
  month: [],
  projects: [],
  models: [],
  activity: { activities: [], models: [] },
  activityDaily: [],
  tools: [],
  commands: [],
  skills: [],
  mcp: [],
  agentTypes: [],
  prev: withPrev ? { summary: { costUsd: 2 }, daily: [], projects: [] } : null,
});

describe("datos del Resumen", () => {
  it("una sola petición con el mes y el periodo anterior", async () => {
    const filter: Filter = { from: 10, to: 20, agents: ["claude-code"] };
    const prev: Filter = { from: 0, to: 10, agents: ["claude-code"] };
    const invoke = vi.fn(async () => snapshot(true));
    const data = await loadDashboard(invoke, filter, prev, 5, ["summary", "prev"]);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("get_dashboard_snapshot", {
      request: { filter, tz: expect.any(String), monthFrom: 5, previous: prev, sections: ["summary", "prev"] },
    });
    expect(data.filter).toBe(filter);
    expect(data.summary.costUsd).toBe(1);
    expect(data.prev?.filter).toBe(prev);
    expect(data.prev?.summary.costUsd).toBe(2);
  });

  it("sin comparación", async () => {
    const filter: Filter = {};
    const invoke = vi.fn(async () => snapshot(false));
    const data = await loadDashboard(invoke, filter, null, 7, ["prev"]);
    expect(invoke).toHaveBeenCalledWith("get_dashboard_snapshot", {
      request: { filter, tz: expect.any(String), monthFrom: 7, previous: null, sections: ["prev"] },
    });
    expect(data.prev).toBeNull();
  });

  it("sin comparación no hay periodo anterior aunque la respuesta lo traiga", async () => {
    const invoke = vi.fn(async () => snapshot(true));
    const data = await loadDashboard(invoke, {}, null, 7, ["prev"]);
    expect(data.prev).toBeNull();
  });

  it("el periodo anterior pedido pero ausente en la respuesta queda a null", async () => {
    const invoke = vi.fn(async () => ({}));
    const data = await loadDashboard(invoke, {}, { to: 5 }, 7, ["prev"]);
    expect(data.prev).toBeNull();
  });
});

describe("clave del Resumen en la caché", () => {
  const f: Filter = { from: 10, agents: ["a"] };
  const prev: Filter = { from: 0, to: 10, agents: ["a"] };
  const s: DashboardSection[] = ["summary", "daily"];

  it("es la misma para el mismo filtro, periodo anterior, mes y apartados", () => {
    expect(dashboardKey({ agents: ["a"], from: 10 }, prev, 5, ["daily", "summary", "daily"])).toBe(dashboardKey(f, prev, 5, s));
  });

  it.each([
    ["el filtro", dashboardKey({ from: 11, agents: ["a"] }, prev, 5, s)],
    ["la comparación", dashboardKey(f, null, 5, s)],
    ["el mes", dashboardKey(f, prev, 6, s)],
    ["un apartado más", dashboardKey(f, prev, 5, [...s, "month"])],
    ["un apartado menos", dashboardKey(f, prev, 5, ["summary"])],
    ["ningún apartado", dashboardKey(f, prev, 5, [])],
  ])("cambia con %s", (_, other) => {
    expect(other).not.toBe(dashboardKey(f, prev, 5, s));
  });
});
