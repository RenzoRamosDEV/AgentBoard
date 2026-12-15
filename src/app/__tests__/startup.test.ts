// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";

const { settings, render } = vi.hoisted(() => ({ settings: vi.fn(), render: vi.fn() }));
vi.mock("../../lib/api", () => ({ api: { settings } }));
vi.mock("react-dom/client", () => ({ default: { createRoot: () => ({ render }) } }));
vi.mock("../Root", () => ({ default: () => null, browserStorage: () => localStorage }));
vi.mock("../../tray/TrayWindow", () => ({ TrayWindow: () => null }));

afterEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
  localStorage.clear();
});

it.each(["/", "/?panel=1"])("carga el idioma guardado antes de pintar %s", async (path) => {
  window.history.replaceState(null, "", path);
  vi.stubGlobal("__TAURI_INTERNALS__", {});
  localStorage.setItem("language", "es");
  let resolveSettings!: (value: { language: "fr" }) => void;
  settings.mockReturnValue(new Promise((resolve) => { resolveSettings = resolve; }));
  const { t } = await import("../../lib/i18n");
  render.mockImplementation(() => t("Abrir AgentBoard"));
  const start = import("../../main");
  await vi.waitFor(() => expect(settings).toHaveBeenCalledOnce());
  expect(render).not.toHaveBeenCalled();
  resolveSettings({ language: "fr" });
  await start;
  expect(render).toHaveBeenCalledOnce();
  expect(render.mock.results[0].value).toBe("Ouvrir AgentBoard");
});
