// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ComponentType } from "react";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AppShell, onlyLooks, type ScreenProps } from "../App";
import { queryStore } from "../../lib/query";
import { setLang } from "../../lib/i18n";
import type { Listen } from "../../lib/live";
import type { ScreenId } from "../../lib/nav";
import type { Settings, SettingsPatch } from "../../lib/api";
import { accentSet } from "../../lib/accent";

setLang("es");

/** Pintados de las pantallas falsas. */
let screenRenders = 0;

/** Pantallas falsas: muestran su id y exponen la navegación. */
const Fake = (id: string) =>
  function FakeScreen({ nav, projectKey, sessionId, pull, saveSettings }: ScreenProps) {
    screenRenders++;
    return (
      <div data-testid="screen">
        {id}
        {projectKey && ` p=${projectKey}`}
        {sessionId && ` s=${sessionId}`}
        {pull && ` pr=${pull.owner}/${pull.repo}#${pull.number}`}
        <button onClick={() => nav.openPullRequest({ owner: "octo", repo: "hello", number: 12, title: "feat: modo oscuro" })}>abrir PR</button>
        <button onClick={() => nav.openProject("C:/src/agentboard", "agentboard")}>abrir proyecto</button>
        <button onClick={() => nav.openSession("abcdef123456")}>abrir sesión</button>
        <button onClick={() => nav.openSettings("presupuesto")}>ir al presupuesto</button>
        {id === "settings" && <button onClick={() => void saveSettings({ language: "pt" })}>Português</button>}
        {id === "settings" && <button onClick={() => void saveSettings({ theme: "piedra" })}>Tema piedra</button>}
      </div>
    );
  };
const ids: ScreenId[] = ["overview", "daily", "agent", "model", "projects", "activity", "git", "tools", "shell", "skills", "mcp", "agentTypes", "pricing", "settings"];
const screens = Object.fromEntries(ids.map((id) => [id, Fake(id)])) as Record<ScreenId, ComponentType<ScreenProps>>;
const details = { project: Fake("project"), session: Fake("session"), pull: Fake("pull") };

function fakeListen() {
  const handlers = new Map<string, (e: { payload: unknown }) => void>();
  const listen: Listen = (event, cb) => {
    handlers.set(event, cb as (e: { payload: unknown }) => void);
    return Promise.resolve(() => handlers.delete(event));
  };
  return { listen, emit: (event: string, payload: unknown = null) => handlers.get(event)?.({ payload }) };
}

const memStorage = (init: Record<string, string> = {}) => {
  const m = new Map(Object.entries(init));
  return { m, getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};

let dataInfo = { firstTs: 1, calls: 10, watchedFiles: 212, lastScan: 1 };
const baseSettings: Settings = { language: "es", monthlyBudget: null, dailyBudget: null, budgets: [], alertAt80: true, alertAt100: true, trayShowsToday: false, memoryOnly: false, keepHistory: false, accent: "#3aa0f2", theme: "oscuro", githubUser: null, githubEmails: [] };
let settings = baseSettings;

beforeEach(() => {
  dataInfo = { firstTs: 1, calls: 10, watchedFiles: 212, lastScan: 1 };
  settings = baseSettings;
  mockIPC((cmd, args) => {
    if (cmd === "get_data_info") return dataInfo;
    if (cmd === "get_settings") return settings;
    if (cmd === "set_settings") return (settings = { ...settings, ...(args as { settings: SettingsPatch }).settings });
    if (cmd === "list_agents" || cmd === "list_projects" || cmd === "list_project_summaries") return [];
    if (cmd === "list_sessions") return { rows: [], total: 0 };
    return null;
  });
});
afterEach(() => {
  clearMocks();
  document.documentElement.removeAttribute("style");
  document.documentElement.removeAttribute("data-theme");
});

const mount = (storage = memStorage(), l = fakeListen(), initial: Settings | null = settings) => {
  render(<AppShell screens={screens} details={details} listen={l.listen} storage={storage} initialSettings={initial} initialLang="es" />);
  return { storage, ...l };
};

describe("App", () => {
  it("abre la pantalla recordada y recuerda la que se elige", async () => {
    const { storage } = mount(memStorage({ "agentboard.screen": "git" }));
    expect((await screen.findByTestId("screen")).textContent).toContain("git");
    fireEvent.click(screen.getByRole("button", { name: "Precios" }));
    expect((await screen.findByTestId("screen")).textContent).toContain("pricing");
    expect(storage.m.get("agentboard.screen")).toBe("pricing");
  });

  it("cada pantalla se abre arriba, no a la altura de la anterior", async () => {
    mount(memStorage({ "agentboard.screen": "git" }));
    await screen.findByTestId("screen");
    const page = document.scrollingElement ?? document.documentElement;
    page.scrollTop = 900;
    fireEvent.click(screen.getByRole("button", { name: "Precios" }));
    expect((await screen.findByTestId("screen")).textContent).toContain("pricing");
    expect(page.scrollTop).toBe(0);
  });

  it("un apartado de Ajustes también se abre arriba", async () => {
    mount(memStorage({ "agentboard.screen": "git" }));
    await screen.findByTestId("screen");
    const page = document.scrollingElement ?? document.documentElement;
    page.scrollTop = 900;
    fireEvent.click(screen.getByRole("button", { name: "ir al presupuesto" }));
    expect((await screen.findByTestId("screen")).textContent).toMatch(/^settings/);
    expect(page.scrollTop).toBe(0);
  });

  it("detalle de proyecto y de sesión con migas", async () => {
    mount(memStorage({ language: "es" }));
    fireEvent.click(await screen.findByRole("button", { name: "abrir proyecto" }));
    expect((await screen.findByTestId("screen")).textContent).toContain("project p=C:/src/agentboard");
    const crumbs = screen.getByRole("navigation", { name: "Migas" });
    expect(crumbs.textContent).toBe("Proyectos›agentboard");
    fireEvent.click(screen.getByRole("button", { name: "abrir sesión" }));
    expect((await screen.findByTestId("screen")).textContent).toContain("session");
    expect(screen.getByRole("navigation", { name: "Migas" }).textContent).toBe("Proyectos›agentboard›sesión abcdef12");
    const migas = () => within(screen.getByRole("navigation", { name: "Migas" }));
    fireEvent.click(migas().getByRole("button", { name: "agentboard" }));
    expect((await screen.findByTestId("screen")).textContent).toContain("project p=C:/src/agentboard");
    fireEvent.click(migas().getByRole("button", { name: "Proyectos" }));
    expect((await screen.findByTestId("screen")).textContent).toMatch(/^projects/);
  });

  it("detalle de una pull request con migas que vuelven a Git", async () => {
    const { storage } = mount(memStorage({ language: "es" }));
    fireEvent.click(await screen.findByRole("button", { name: "abrir PR" }));
    expect((await screen.findByTestId("screen")).textContent).toContain("pull pr=octo/hello#12");
    expect(screen.getByRole("navigation", { name: "Migas" }).textContent).toBe("Git›#12 feat: modo oscuro");
    fireEvent.click(within(screen.getByRole("navigation", { name: "Migas" })).getByRole("button", { name: "Git" }));
    expect((await screen.findByTestId("screen")).textContent).toMatch(/^git/);
    expect(screen.queryByRole("navigation", { name: "Migas" })).toBeNull();
    expect(storage.m.get("agentboard.screen")).toBe("git");
  });

  it("aplica el acento de los ajustes desde el primer pintado", () => {
    const { storage } = mount(memStorage({ "agentboard.accent": "#8fb0e8" }));
    expect(document.documentElement.style.getPropertyValue("--accent")).toBe("#3aa0f2");
    expect(storage.m.get("agentboard.accent")).toBe("#3aa0f2");
  });

  it("el tema de los ajustes manda sobre el recordado y el acento se ajusta a él", () => {
    settings = { ...baseSettings, theme: "piedra" };
    const { storage } = mount(memStorage({ "agentboard.theme": "oscuro", "agentboard.accent": "#8fb0e8" }));
    expect(document.documentElement.getAttribute("data-theme")).toBe("piedra");
    expect(storage.m.get("agentboard.theme")).toBe("piedra");
    expect(document.documentElement.style.getPropertyValue("--accent")).toBe(accentSet("#3aa0f2", "piedra").accent);
  });

  it.each([
    ["solo un acento recordado (usuario existente)", { "agentboard.accent": "#8fb0e8" }, "oscuro"],
    ["nada recordado (instalación nueva)", {}, "piedra"],
  ])("sin ajustes legibles, %s → %s", (_, stored, expected) => {
    mount(memStorage(stored as Record<string, string>), fakeListen(), null);
    expect(document.documentElement.getAttribute("data-theme")).toBe(expected);
  });

  it("guardar otro tema lo aplica y reajusta el acento", async () => {
    const { storage } = mount(memStorage({ "agentboard.screen": "settings" }));
    expect(document.documentElement.getAttribute("data-theme")).toBe("oscuro");
    fireEvent.click(screen.getByRole("button", { name: "Tema piedra" }));
    await waitFor(() => expect(document.documentElement.getAttribute("data-theme")).toBe("piedra"));
    expect(storage.m.get("agentboard.theme")).toBe("piedra");
    expect(document.documentElement.style.getPropertyValue("--accent")).toBe(accentSet("#3aa0f2", "piedra").accent);
  });

  it("guardar solo el tema no deja obsoletos los datos cargados; cambiar el idioma sí", async () => {
    mount(memStorage({ "agentboard.screen": "settings" }));
    const before = queryStore.generation();
    fireEvent.click(screen.getByRole("button", { name: "Tema piedra" }));
    await waitFor(() => expect(document.documentElement.getAttribute("data-theme")).toBe("piedra"));
    expect(queryStore.generation()).toBe(before);
    fireEvent.click(screen.getByRole("button", { name: "Português" }));
    await waitFor(() => expect(queryStore.generation()).toBe(before + 1));
  });

  it("onlyLooks distingue los ajustes de aspecto de los que cambian datos", () => {
    expect(onlyLooks({ theme: "piedra" })).toBe(true);
    expect(onlyLooks({ theme: "oscuro", accent: "#3aa0f2" })).toBe(true);
    expect(onlyLooks({ accent: "#3aa0f2", monthlyBudget: 10 })).toBe(false);
    expect(onlyLooks({ language: "en" })).toBe(false);
  });

  it("primer arranque hasta ingest://done", async () => {
    dataInfo = { firstTs: null as unknown as number, calls: 0, watchedFiles: 0, lastScan: null as unknown as number };
    const { emit } = mount();
    expect(await screen.findByText("Leyendo tus logs…")).toBeTruthy();
    act(() => emit("ingest://done"));
    await waitFor(() => expect(screen.queryByText("Leyendo tus logs…")).toBeNull());
  });

  it("conserva el idioma anterior hasta poder pintar la interfaz traducida", async () => {
    const storage = memStorage({ "agentboard.screen": "settings", language: "es" });
    mount(storage);
    fireEvent.click(screen.getByRole("button", { name: "Português" }));
    expect(screen.getByRole("button", { name: "Gasto diario" })).toBeTruthy();
    expect(await screen.findByRole("button", { name: "Gasto diário" })).toBeTruthy();
    expect(storage.m.get("language")).toBe("pt");
    expect(document.documentElement.lang).toBe("pt");
  });

  it("pie con los archivos vigilados", async () => {
    mount();
    expect(await screen.findByText("Local · 212 archivos")).toBeTruthy();
  });

  it("un aviso de datos actualiza el pie sin volver a pintar la pantalla activa", async () => {
    const { emit } = mount();
    await screen.findByText("Local · 212 archivos");
    const before = screenRenders;
    dataInfo = { ...dataInfo, watchedFiles: 300 };
    act(() => emit("data:changed", { generation: 1, agents: [], days: [] }));
    expect(await screen.findByText("Local · 300 archivos")).toBeTruthy();
    expect(screenRenders).toBe(before);
  });

  it("oculta no relee el estado de los datos con cada aviso: una vez al volver a ser visible", async () => {
    const calls: string[] = [];
    mockIPC((cmd) => {
      calls.push(cmd);
      if (cmd === "get_data_info") return dataInfo;
      if (cmd === "get_settings") return settings;
      if (cmd === "list_agents" || cmd === "list_projects") return [];
      return null;
    });
    const { emit } = mount();
    await screen.findByText(/212/);
    const reads = () => calls.filter((c) => c === "get_data_info").length;
    const before = reads();
    const setVisibility = (state: "visible" | "hidden") =>
      act(() => {
        Object.defineProperty(document, "visibilityState", { value: state, configurable: true });
        document.dispatchEvent(new Event("visibilitychange"));
      });
    try {
      setVisibility("hidden");
      for (let g = 1; g <= 3; g++) act(() => emit("data:changed", { generation: g, agents: [], days: [] }));
      await act(async () => undefined);
      expect(reads()).toBe(before);
      setVisibility("visible");
      await waitFor(() => expect(reads()).toBe(before + 1));
    } finally {
      Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
    }
  });

  it("Ctrl+K abre la paleta y elegir una pantalla navega", async () => {
    mount();
    await screen.findByTestId("screen");
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    const input = await screen.findByRole("combobox", { name: "Buscar" });
    fireEvent.change(input, { target: { value: "herramientas" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect((await screen.findByTestId("screen")).textContent).toMatch(/^tools/);
    expect(screen.queryByRole("combobox")).toBeNull();
  });

  it("Ajustes solo se abre desde la barra lateral, no desde la barra superior", async () => {
    mount();
    await screen.findByTestId("screen");
    const ajustes = screen.getAllByRole("button", { name: "Ajustes" });
    expect(ajustes.filter((b) => b.closest(".topbar"))).toHaveLength(0);
    expect(ajustes).toHaveLength(1);
    fireEvent.click(ajustes[0]);
    expect((await screen.findByTestId("screen")).textContent).toMatch(/^settings/);
  });

  describe("una pantalla que falla al pintarse", () => {
    let failing = true;
    function Broken() {
      if (failing) throw new Error("names.join is not a function");
      return <div data-testid="screen">recuperada</div>;
    }
    const mountBroken = (storage = memStorage({ "agentboard.screen": "agent", language: "es" })) =>
      render(<AppShell screens={{ ...screens, agent: Broken }} details={details} listen={fakeListen().listen} storage={storage} initialSettings={settings} initialLang="es" />);
    let consoleError: ReturnType<typeof vi.spyOn>;
    beforeEach(() => {
      failing = true;
      consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    });
    afterEach(() => vi.restoreAllMocks());

    it("muestra el estado de error en su sitio, con la navegación visible, y lo registra", async () => {
      mountBroken();
      const alert = await screen.findByRole("alert");
      expect(alert.textContent).toContain("Algo salió mal");
      expect(alert.textContent).toContain("names.join is not a function");
      expect(alert.closest("main")).toBeTruthy();
      expect(screen.getByRole("button", { name: "Precios" })).toBeTruthy();
      expect(screen.getByRole("radiogroup", { name: "Periodo" })).toBeTruthy();
      expect(consoleError.mock.calls.some((args: unknown[]) => args.some((a) => a instanceof Error && a.message === "names.join is not a function"))).toBe(true);
    });

    it("al cambiar de pantalla se ve normal", async () => {
      mountBroken();
      await screen.findByRole("alert");
      fireEvent.click(screen.getByRole("button", { name: "Precios" }));
      expect((await screen.findByTestId("screen")).textContent).toMatch(/^pricing/);
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("«Reintentar» vuelve a pintar la pantalla", async () => {
      mountBroken();
      const alert = await screen.findByRole("alert");
      failing = false;
      fireEvent.click(within(alert).getByRole("button", { name: "Reintentar" }));
      expect((await screen.findByTestId("screen")).textContent).toBe("recuperada");
    });
  });
});
