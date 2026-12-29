// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { TrayWindow } from "../TrayWindow";
import { Logo } from "../../components/Logo";
import { resetAll, SETTINGS } from "../../screens/__tests__/harness";
import { getLang } from "../../lib/i18n";
import type { Listen } from "../../lib/live";
import { accentSet } from "../../lib/accent";
import { RAINBOW, rainbowHex } from "../../lib/rainbow";
import { applyAccent } from "../../lib/theme";

vi.mock("../../lib/locales/pt", () => { throw new Error("diccionario no disponible"); });

const NOW = new Date(2026, 11, 12, 15, 30).getTime();
beforeEach(() => {
  resetAll();
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
});
afterEach(() => {
  vi.useRealTimers();
  document.documentElement.removeAttribute("style");
  document.documentElement.removeAttribute("data-theme");
});

const HOUR = 3_600_000;
const summary = (costUsd: number) => ({ costUsd, calls: 1, sessions: 1, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0, unpricedModels: [] });
const project = (key: string, label: string, costUsd: number) => ({ key, label, costUsd, calls: 1, errors: 0, cacheHit: 0, hasPrice: true, sessions: 1, overheadTokens: 0 });

function setup(settings = SETTINGS, initialSettings?: typeof SETTINGS) {
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  mockIPC((cmd, a) => {
    const args = (a ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args });
    const f = (args.filter ?? {}) as { from?: number; to?: number };
    switch (cmd) {
      case "get_settings":
        return settings;
      case "get_summary":
        return summary(f.from === NOW - HOUR ? 3 : f.to !== undefined ? 8 : 12);
      case "get_timeseries":
        return [{ ts: new Date(2026, 11, 12, 9).getTime(), costUsd: 4, calls: 1, sessions: 1, inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0 }];
      case "get_breakdown":
        return [project("/w/atlas", "atlas", 6), project("", "", 3), project("/w/web", "web", 2), project("/w/cli", "cli", 1)];
      default:
        return null;
    }
  });
  const handlers: Record<string, () => void> = {};
  const listen: Listen = async (event, cb) => {
    handlers[event] = () => cb({ payload: { generation: 1 } as never });
    return () => {};
  };
  render(<TrayWindow listen={listen} initialSettings={initialSettings} />);
  return { calls, handlers };
}

describe("Ventana de la bandeja", () => {
  it("gasto de hoy en acento, ritmo, variación frente a ayer y gasto por horas", async () => {
    setup();
    expect(await screen.findByText("Gasto de hoy · 12 dic 2026")).toBeTruthy();
    expect(document.querySelector(".tray-spend")!.textContent).toBe("$12.00");
    expect(screen.getByText("$3.00/h ahora")).toBeTruthy();
    expect(screen.getByText(/vs ayer/).textContent).toContain("50");
    expect(screen.getByRole("img", { name: "Gasto por horas de hoy" })).toBeTruthy();
    expect(screen.getByText(/^Actualizado hace/)).toBeTruthy();
  });

  it("tres proyectos de hoy, con «(sin proyecto)»", async () => {
    setup();
    const names = await screen.findAllByTestId("tray-project");
    expect(names.map((n) => n.textContent)).toEqual(["atlas", "(sin proyecto)", "web"]);
  });

  it("sin presupuesto diario no hay bloque; con él, sí", async () => {
    setup();
    await screen.findByText("$3.00/h ahora");
    expect(screen.queryByText("Presupuesto diario")).toBeNull();
  });

  it("presupuesto diario cuando existe", async () => {
    setup({ ...SETTINGS, dailyBudget: 20 });
    expect(await screen.findByText("Presupuesto diario")).toBeTruthy();
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("60");
  });

  it("idioma y acento de los ajustes", async () => {
    setup({ ...SETTINGS, language: "en", accent: "#57c785" });
    expect(await screen.findByRole("button", { name: "Open AgentBoard" })).toBeTruthy();
    expect(getLang()).toBe("en");
    expect(document.documentElement.style.getPropertyValue("--accent")).toBe("#57c785");
  });

  it("muestra los datos con el idioma anterior si falla la carga del diccionario", async () => {
    setup({ ...SETTINGS, language: "pt" });
    expect(await screen.findByText("$3.00/h ahora")).toBeTruthy();
    expect(getLang()).toBe("es");
  });

  it("modo arcoíris: el mismo tono que la ventana principal a esta hora", async () => {
    setup({ ...SETTINGS, accent: RAINBOW });
    const expected = accentSet(rainbowHex(NOW)).accent;
    await waitFor(() => expect(document.documentElement.style.getPropertyValue("--accent")).toBe(expected));
    applyAccent("#57c785", document.documentElement, null, "oscuro");
  });

  it.each(["piedra", "oscuro"] as const)("usa el mismo tema que la ventana principal (%s) y ajusta el acento a él", async (theme) => {
    setup({ ...SETTINGS, theme, accent: "#f2a33a" });
    await waitFor(() => expect(document.documentElement.getAttribute("data-theme")).toBe(theme));
    expect(document.documentElement.style.getPropertyValue("--accent")).toBe(accentSet("#f2a33a", theme).accent);
  });

  it("refresca con data:changed y panel://shown", async () => {
    const { calls, handlers } = setup(SETTINGS, SETTINGS);
    await screen.findByText("$3.00/h ahora");
    const readSettings = () => calls.filter(({ cmd }) => cmd === "get_settings").length;
    expect(readSettings()).toBe(0);
    const n = () => calls.filter((c) => c.cmd === "get_breakdown").length;
    const before = n();
    await act(async () => handlers["panel://shown"]());
    await waitFor(() => expect(n()).toBe(before + 1));
    expect(readSettings()).toBe(1);
    await act(async () => handlers["data:changed"]());
    await waitFor(() => expect(n()).toBe(before + 2));
  });

  it("oculto no recarga con data:changed; al abrirse sí, una vez", async () => {
    const { calls, handlers } = setup();
    await screen.findByText("$3.00/h ahora");
    const n = () => calls.filter((c) => c.cmd === "get_breakdown").length;
    const before = n();
    const setVisibility = (state: "visible" | "hidden") => {
      Object.defineProperty(document, "visibilityState", { value: state, configurable: true });
      document.dispatchEvent(new Event("visibilitychange"));
    };
    try {
      setVisibility("hidden");
      await act(async () => {
        handlers["data:changed"]();
        handlers["data:changed"]();
      });
      expect(n()).toBe(before);
      setVisibility("visible");
      await act(async () => handlers["panel://shown"]());
      await waitFor(() => expect(n()).toBe(before + 1));
    } finally {
      Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
    }
  });

  it("«Abrir AgentBoard» muestra la ventana principal", async () => {
    const { calls } = setup();
    fireEvent.click(await screen.findByRole("button", { name: "Abrir AgentBoard" }));
    await waitFor(() => expect(calls.some((c) => c.cmd === "show_main")).toBe(true));
  });

  it("la cabecera lleva la misma marca del gato que la barra lateral", async () => {
    const expected = render(<Logo />).container.querySelector(".logo-icon")!.outerHTML;
    setup();
    await screen.findByText("Gasto de hoy · 12 dic 2026");
    const head = document.querySelector(".tray-head .logo-icon")!;
    expect(head.outerHTML).toBe(expected);
    expect(head.querySelector("path")!.getAttribute("d")!.startsWith("M64.97 0C")).toBe(true);
  });
});
