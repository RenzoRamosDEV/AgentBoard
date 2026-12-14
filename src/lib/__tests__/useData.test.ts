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
  dailyByProject: [],
  dailyByTool: [],
  month: [],
  projects: [],
  branches: null,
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
  it("una sola petición con el mes, la vista por ramas y el periodo anterior", async () => {
    const filter: Filter = { from: 10, to: 20, agents: ["claude-code"] };
    const prev: Filter = { from: 0, to: 10, agents: ["claude-code"] };
    const invoke = vi.fn(async () => snapshot(true));
    const data = await loadDashboard(invoke, filter, "proyecto", prev, 5, ["summary", "prev"]);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("get_dashboard_snapshot", {
      request: { filter, tz: expect.any(String), monthFrom: 5, branchView: true, previous: prev, sections: ["summary", "prev"] },
    });
    expect(data.filter).toBe(filter);
    expect(data.summary.costUsd).toBe(1);
    expect(data.prev?.filter).toBe(prev);
    expect(data.prev?.summary.costUsd).toBe(2);
  });

  it("sin comparación ni proyecto único", async () => {
    const filter: Filter = {};
    const invoke = vi.fn(async () => snapshot(false));
    const data = await loadDashboard(invoke, filter, null, null, 7, ["prev", "branches"]);
    expect(invoke).toHaveBeenCalledWith("get_dashboard_snapshot", {
      request: { filter, tz: expect.any(String), monthFrom: 7, branchView: false, previous: null, sections: ["prev", "branches"] },
    });
    expect(data.prev).toBeNull();
    expect(data.branches).toBeNull();
  });

  it("sin comparación no hay periodo anterior aunque la respuesta lo traiga", async () => {
    const invoke = vi.fn(async () => snapshot(true));
    const data = await loadDashboard(invoke, {}, null, null, 7, ["prev"]);
    expect(data.prev).toBeNull();
  });

  it("ramas y periodo anterior pedidos pero ausentes en la respuesta quedan a null", async () => {
    const invoke = vi.fn(async () => ({}));
    const data = await loadDashboard(invoke, {}, null, null, 7, ["prev", "branches"]);
    expect(data.prev).toBeNull();
    expect(data.branches).toBeNull();
  });
});

describe("clave del Resumen en la caché", () => {
  const f: Filter = { from: 10, agents: ["a"] };
  const prev: Filter = { from: 0, to: 10, agents: ["a"] };
  const s: DashboardSection[] = ["summary", "daily"];

  it("es la misma para el mismo filtro, proyecto único, periodo anterior, mes y apartados", () => {
    expect(dashboardKey({ agents: ["a"], from: 10 }, null, prev, 5, ["daily", "summary", "daily"])).toBe(dashboardKey(f, null, prev, 5, s));
  });

  it.each([
    ["el filtro", dashboardKey({ from: 11, agents: ["a"] }, null, prev, 5, s)],
    ["el proyecto único", dashboardKey(f, "p", prev, 5, s)],
    ["la comparación", dashboardKey(f, null, null, 5, s)],
    ["el mes", dashboardKey(f, null, prev, 6, s)],
    ["un apartado más", dashboardKey(f, null, prev, 5, [...s, "month"])],
    ["un apartado menos", dashboardKey(f, null, prev, 5, ["summary"])],
    ["ningún apartado", dashboardKey(f, null, prev, 5, [])],
  ])("cambia con %s", (_, other) => {
    expect(other).not.toBe(dashboardKey(f, null, prev, 5, s));
  });
});
