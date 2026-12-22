// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { api } from "../../lib/api";
import type { DashboardSnapshot } from "../../lib/useData";
import { createMockHandler, installMocks } from "../mock";

beforeEach(() => {
  // Sin las relecturas simuladas cada 20 s.
  vi.useFakeTimers();
  localStorage.clear();
  installMocks();
});
afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

describe("datos de ejemplo de los contratos nuevos", () => {
  it("Git: repos y serie diaria", async () => {
    const g = await api.gitOverview({});
    expect(g.repos).toBeGreaterThan(0);
    expect(g.daily.length).toBeGreaterThan(0);
  });

  it("Pull requests: abiertas de varios proyectos, una en borrador y su detalle", async () => {
    const list = await api.pullRequests({});
    expect(new Set(list.pulls.map((p) => p.project)).size).toBeGreaterThan(1);
    expect(list.pulls.some((p) => p.draft)).toBe(true);
    const first = list.pulls[0];
    const d = await api.pullRequestDetail(first.owner, first.repo, first.number);
    expect([d.owner, d.repo, d.number, d.title]).toEqual([first.owner, first.repo, first.number, first.title]);
    expect(d.files.some((f) => f.patch === null)).toBe(true);
    expect(d.comments.length).toBeGreaterThan(0);
  });

  it("Pull requests: el periodo filtra por fecha de creación", async () => {
    const all = await api.pullRequests({});
    const from = Math.max(...all.pulls.map((p) => p.createdAt));
    const recent = await api.pullRequests({ from });
    expect(recent.pulls.length).toBeGreaterThan(0);
    expect(recent.pulls.length).toBeLessThan(all.pulls.length);
    expect(recent.pulls.every((p) => p.createdAt >= from)).toBe(true);
  });

  it("GitHub: perfil con 371 días", async () => {
    const p = await api.githubProfile();
    expect(p?.days).toHaveLength(371);
    expect(p?.login).toBeTruthy();
  });

  it("ajustes con acento y cuenta de GitHub", async () => {
    const s = await api.settings();
    expect(s.accent).toMatch(/^#[0-9a-f]{6}$/i);
    expect(s).toHaveProperty("githubUser");
    expect(s.githubEmails).toEqual(["583231+octocat@users.noreply.github.com"]);
    expect(s).not.toHaveProperty("githubToken");
  });

  it("fusiona dos parches y permite vaciar un presupuesto", async () => {
    const handle = createMockHandler();
    handle("set_settings", { settings: { language: "fr" } });
    const saved = handle("set_settings", { settings: { dailyBudget: null } });
    expect(saved).toMatchObject({ language: "fr", dailyBudget: null, githubUser: "octocat" });
    expect(handle("get_settings", {})).toEqual(saved);
  });

  it("cuenta de GitHub conectada, código de dispositivo y desconexión", async () => {
    expect(await api.githubAccount()).toEqual({ login: "octocat", emails: ["583231+octocat@users.noreply.github.com"] });
    const code = await api.githubLoginStart();
    expect(code).toEqual({ userCode: "WDJB-MJHT", verificationUri: "https://github.com/login/device", expiresAt: expect.any(Number) });
    expect(code).not.toHaveProperty("deviceCode");
    expect(await api.githubLoginWait()).toEqual({ login: "octocat", emails: ["583231+octocat@users.noreply.github.com"] });
    expect(await api.githubLogout()).toEqual({ revokeUrl: "https://github.com/settings/connections/applications/Ov23libfMjeskbWAXMVm" });
  });
});

describe("estado de las fuentes de ejemplo", () => {
  it("varios proveedores, uno con avisos, el vigilante activo y sin rutas", async () => {
    const s = await api.sourcesStatus();
    expect(s.sources.length).toBeGreaterThanOrEqual(3);
    expect(new Set(s.sources.map((x) => x.health))).toEqual(new Set(["ok", "warning", "empty"]));
    expect(s.watcher).toEqual({ state: "active" });
    expect(JSON.stringify(s)).not.toMatch(/[/\\]/);
  });

  it("volver a escanear avisa con el estado nuevo", async () => {
    const before = (await api.sourcesStatus()).sources[0].lastScan ?? 0;
    const seen: unknown[] = [];
    const { listen } = await import("@tauri-apps/api/event");
    await listen("sources://status", (e) => seen.push(e.payload));
    await api.rescanSources();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(seen).toHaveLength(1);
    expect((seen[0] as { sources: { lastScan: number }[] }).sources[0].lastScan).toBeGreaterThan(before);
  });
});

describe("createMockHandler", () => {
  it.each(["dailyByProject", "dailyByTool", "branches", "sumary"])("rechaza el apartado desconocido %s", (section) => {
    const handle = createMockHandler();
    expect(() => handle("get_dashboard_snapshot", {
      request: { filter: {}, tz: "UTC", monthFrom: 0, previous: null, sections: ["summary", section] },
    })).toThrow(`unknown variant \`${section}\``);
  });

  it("responde como los mocks instalados, sin IPC", () => {
    const handle = createMockHandler();
    expect((handle("get_settings", {}) as { accent: string }).accent).toBe("#f2a33a");
    expect(handle("no_existe", {})).toBeNull();
  });

  it("sin diálogo nativo, la copia de ajustes se descarga en el navegador con el nombre propuesto", async () => {
    const created = vi.fn((_: Blob) => "blob:ajustes");
    const revoked = vi.fn();
    Object.assign(URL, { createObjectURL: created, revokeObjectURL: revoked });
    const clicks: HTMLAnchorElement[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      clicks.push(this);
    });
    const out = createMockHandler()("export_settings_file", { contents: '{"format":"agentboard-settings"}' });
    expect(out).toBe("agentboard-settings.json");
    expect(clicks).toHaveLength(1);
    expect(clicks[0].download).toBe("agentboard-settings.json");
    expect(clicks[0].href).toBe("blob:ajustes");
    expect(await created.mock.calls[0][0].text()).toBe('{"format":"agentboard-settings"}');
    expect(revoked).toHaveBeenCalledWith("blob:ajustes");
  });

  it("el snapshot devuelve solo los apartados pedidos, como el backend", () => {
    const handle = createMockHandler();
    const request = (sections: string[], previous: object | null = null) => ({ request: { filter: {}, tz: "UTC", monthFrom: 0, previous, sections } });
    expect(Object.keys(handle("get_dashboard_snapshot", request([])) as object)).toEqual([]);
    expect(Object.keys(handle("get_dashboard_snapshot", request(["month", "summary"])) as object).sort()).toEqual(["month", "summary"]);
    expect(Object.keys(handle("get_dashboard_snapshot", request(["prev"])) as object)).toEqual([]);
    expect(Object.keys(handle("get_dashboard_snapshot", request(["prev"], { to: 5 })) as object)).toEqual(["prev"]);
  });

  it.each([
    { filter: {}, days: 30 },
    { filter: { from: 0 }, days: 14 },
  ])("genera las series y la actividad del snapshot con $days días", ({ filter, days }) => {
    const url = window.location.href;
    window.history.replaceState(null, "", "?history=30");
    try {
      const handle = createMockHandler();
      const { dailyByAgent, dailyByModel, activity, activityDaily } =
        handle("get_dashboard_snapshot", {
          request: { filter, tz: "UTC", monthFrom: 0, previous: null, sections: ["dailyByAgent", "dailyByModel", "activity", "activityDaily"] },
        }) as Required<DashboardSnapshot>;

      expect(new Set(dailyByAgent.map((point) => point.ts)).size).toBe(days);
      expect(dailyByModel.some((point) => point.key === "gpt-5-codex")).toBe(true);
      expect(activity.activities.some((row) => row.key === "coding")).toBe(true);
      expect(new Set(activityDaily.map((point) => point.ts)).size).toBe(days);

      for (const command of ["get_timeseries_by", "get_activity", "get_activity_daily", "export_data"]) {
        expect(handle(command, {})).toBeNull();
      }
    } finally {
      window.history.replaceState(null, "", url);
    }
  });
});

describe("reconstrucción simulada", () => {
  it("en curso hasta terminar y sin lanzar otra mientras dura", async () => {
    const seen: unknown[] = [];
    const off = await (await import("@tauri-apps/api/event")).listen("rebuild://status", (e) => seen.push(e.payload));
    expect(await api.rebuildStatus()).toEqual({ state: "idle" });
    await api.rebuildCache();
    await api.rebuildCache();
    expect(await api.rebuildStatus()).toEqual({ state: "running" });
    await vi.advanceTimersByTimeAsync(800);
    expect(await api.rebuildStatus()).toEqual({ state: "done" });
    expect(seen).toEqual([{ state: "running" }, { state: "done" }]);
    off();
  });
});
