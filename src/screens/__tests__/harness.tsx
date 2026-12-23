/** Utilidades de los tests de pantallas: backend falso sobre los mocks, almacenes limpios y navegación espía. */
import { vi } from "vitest";
import { render } from "@testing-library/react";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import type { ComponentType } from "react";
import type { Nav, ScreenProps } from "../../app/App";
import type { Settings, SettingsPatch } from "../../lib/api";
import { createMockHandler } from "../../dev/mock";
import { filterStore } from "../../lib/filterStore";
import { setLang } from "../../lib/i18n";
import { queryStore } from "../../lib/query";

type Handler = (args: Record<string, unknown>) => unknown;

/** Instala un IPC falso: lo de `over` y, para el resto, los datos de ejemplo de `dev/mock`. */
export function backend(over: Record<string, Handler> = {}) {
  const base = createMockHandler();
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args: a });
    return cmd in over ? over[cmd](a) : base(cmd, a);
  }, { shouldMockEvents: true });
  return calls;
}

/**
 * Hace que las consultas `cmd` respondan `data`, como el dato que una versión anterior dejaría
 * en la caché al recargar en caliente. Se deshace con `vi.restoreAllMocks()`.
 */
export function cachedAs(cmd: string, data: unknown) {
  const real = queryStore.subscribe;
  return vi.spyOn(queryStore, "subscribe").mockImplementation((id, fetcher, listener) => real(id, id.startsWith(`${cmd}|`) ? async () => data : fetcher, listener));
}

export function resetAll() {
  clearMocks();
  queryStore.clear();
  localStorage.clear();
  filterStore.setPeriod({ kind: "30d" });
  filterStore.showAllAgents();
  filterStore.onlyProject(null, []);
  setLang("es");
}

export const SETTINGS: Settings = {
  language: "es",
  monthlyBudget: null,
  dailyBudget: null,
  budgets: [],
  alertAt80: true,
  alertAt100: true,
  trayShowsToday: false,
  memoryOnly: false,
  keepHistory: false,
  accent: "#f2a33a",
  theme: "oscuro",
  githubUser: null,
  githubEmails: [],
};

export function fakeNav() {
  return { go: vi.fn<Nav["go"]>(), openProject: vi.fn<Nav["openProject"]>(), openSession: vi.fn<Nav["openSession"]>(), openSettings: vi.fn<Nav["openSettings"]>(), openPullRequest: vi.fn<Nav["openPullRequest"]>() };
}

export function renderScreen(Screen: ComponentType<ScreenProps>, props: Partial<ScreenProps> = {}) {
  const nav = fakeNav();
  const saveSettings = vi.fn(async (patch: SettingsPatch) => ({ ...(props.settings ?? SETTINGS), ...patch }));
  const utils = render(<Screen nav={nav} settings={SETTINGS} saveSettings={saveSettings} {...props} />);
  return { ...utils, nav, saveSettings };
}
