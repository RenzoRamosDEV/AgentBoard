// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { api } from "../../lib/api";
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
  it("Git: ramas en los tres estados y un commit sin sesiones", async () => {
    const g = await api.gitOverview({});
    expect(g.repos).toBeGreaterThan(0);
    expect(new Set(g.branches.map((b) => b.status))).toEqual(new Set(["active", "merged", "abandoned"]));
    expect(g.commitsLatest.some((c) => c.costUsd === null)).toBe(true);
    expect(g.daily.length).toBeGreaterThan(0);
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
  it("responde como los mocks instalados, sin IPC", () => {
    const handle = createMockHandler();
    expect((handle("get_settings", {}) as { accent: string }).accent).toBe("#f2a33a");
    expect(handle("no_existe", {})).toBeNull();
  });
});
