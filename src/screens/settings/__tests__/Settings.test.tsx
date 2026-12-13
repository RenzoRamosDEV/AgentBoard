// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Settings } from "../Settings";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import type { Settings as S } from "../../../lib/api";

const saved: S = { ...SETTINGS, monthlyBudget: 250, budgets: [{ kind: "project", key: "/w/atlas-api", label: "atlas-api", monthly: 40 }], alertAt100: false, trayShowsToday: true };

beforeEach(() => resetAll());
afterEach(() => {
  vi.useRealTimers();
  document.documentElement.removeAttribute("style");
});

const section = (name: string) => screen.getByRole("heading", { level: 2, name }).closest("section")!;

describe("Ajustes", () => {
  it("índice con las seis secciones", () => {
    backend();
    renderScreen(Settings, { settings: saved });
    const index = screen.getByRole("navigation", { name: "Secciones de ajustes" });
    expect(within(index).getAllByRole("link").map((a) => a.textContent)).toEqual(["Apariencia", "General", "Datos y privacidad", "Cuenta de GitHub", "Presupuesto", "Acerca de"]);
  });

  describe("Apariencia", () => {
    it("un preajuste se aplica al momento y se guarda con debounce conservando el resto", async () => {
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      fireEvent.click(within(section("Apariencia")).getByRole("button", { name: "Verde" }));
      expect(document.documentElement.style.getPropertyValue("--accent")).toBe("#57c785");
      expect(saveSettings).not.toHaveBeenCalled();
      await act(async () => vi.advanceTimersByTime(500));
      expect(saveSettings).toHaveBeenCalledTimes(1);
      expect(saveSettings.mock.calls[0][0]).toEqual({ ...saved, accent: "#57c785" });
    });

    it("HEX inválido: aviso y no aplica ni guarda", async () => {
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      fireEvent.change(screen.getByLabelText("Color personalizado (HEX)"), { target: { value: "#12345" } });
      expect(screen.getByText("Escribe un color en formato #RRGGBB.")).toBeTruthy();
      expect(document.documentElement.style.getPropertyValue("--accent")).toBe("");
      await act(async () => vi.advanceTimersByTime(500));
      expect(saveSettings).not.toHaveBeenCalled();
    });

    it("ajuste AA visible y «Restablecer»", () => {
      backend();
      renderScreen(Settings, { settings: saved });
      fireEvent.change(screen.getByLabelText("Color personalizado (HEX)"), { target: { value: "#3b4bd8" } });
      expect(screen.getByText(/para llegar a contraste AA/)).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Restablecer" }));
      expect(document.documentElement.style.getPropertyValue("--accent")).toBe("#f2a33a");
    });

    it("derivados y vista previa", () => {
      backend();
      renderScreen(Settings, { settings: saved });
      const s = section("Apariencia");
      for (const token of ["--accent", "--accent-soft", "--accent-muted", "--accent-line", "--accent-ink"]) expect(within(s).getByText(token)).toBeTruthy();
      expect(within(s).getByText("Botón primario")).toBeTruthy();
      expect(within(s).getByText("Presupuesto 37%")).toBeTruthy();
      const chart = s.querySelector(".preview svg.preview-chart")!;
      const [area, line] = [...chart.querySelectorAll("path")];
      expect(line.getAttribute("stroke")).toBe("var(--accent)");
      expect(area.getAttribute("fill")).toBe("var(--accent-area)");
      expect(line.getAttribute("d")).toMatch(/^M0\.0,/);
    });
  });

  describe("General", () => {
    it("idioma del sistema aparece resuelto y elegir otro guarda", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: { ...saved, language: "system" } });
      const radios = within(section("General")).getAllByRole("radio");
      expect(radios.map((r) => r.textContent)).toEqual(["Español", "English", "Português", "Français"]);
      expect(radios.find((r) => r.getAttribute("aria-checked") === "true")!.textContent).toBe("English");
      fireEvent.click(radios[3]);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ ...saved, language: "fr" }));
    });
  });

  describe("Datos y privacidad", () => {
    it("carpetas detectadas y reconstruir con confirmación", async () => {
      const calls = backend({
        list_agents: () => [{ id: "claude-code", name: "Claude Code", logRoot: "~/.claude/projects", costUsd: 0, calls: 0 }],
        get_data_info: () => ({ firstTs: 1, calls: 1, watchedFiles: 212, lastScan: 1 }),
        rebuild_cache: () => null,
      });
      renderScreen(Settings, { settings: saved });
      const s = section("Datos y privacidad");
      expect(await within(s).findByText("~/.claude/projects")).toBeTruthy();
      fireEvent.click(within(s).getByRole("button", { name: "Reconstruir caché…" }));
      const dialog = await screen.findByRole("dialog");
      expect(dialog.textContent).toContain("212 archivos");
      fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
      expect(calls.some((c) => c.cmd === "rebuild_cache")).toBe(false);
      fireEvent.click(within(s).getByRole("button", { name: "Reconstruir caché…" }));
      fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Reconstruir" }));
      await waitFor(() => expect(calls.some((c) => c.cmd === "rebuild_cache")).toBe(true));
    });

    it("modo solo en memoria", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      fireEvent.click(within(section("Datos y privacidad")).getByRole("switch", { name: /Solo en memoria/ }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ ...saved, memoryOnly: true }));
    });
  });

  describe("Presupuesto", () => {
    it("valor no válido: error bajo el campo y no guarda; vaciar guarda null", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: { ...saved, dailyBudget: 15 } });
      const daily = within(section("Presupuesto")).getByLabelText("Presupuesto diario (USD)");
      fireEvent.change(daily, { target: { value: "-3" } });
      fireEvent.blur(daily);
      expect(screen.getByText("Escribe un importe en USD mayor que 0.")).toBeTruthy();
      expect(saveSettings).not.toHaveBeenCalled();
      fireEvent.change(daily, { target: { value: "" } });
      fireEvent.blur(daily);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ ...saved, dailyBudget: null }));
    });

    it("cambiar el mensual conserva los presupuestos por proyecto", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      const monthly = within(section("Presupuesto")).getByLabelText("Presupuesto mensual (USD)");
      fireEvent.change(monthly, { target: { value: "300" } });
      fireEvent.blur(monthly);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ ...saved, monthlyBudget: 300 }));
    });

    it("aviso al 80 %", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      fireEvent.click(within(section("Presupuesto")).getByRole("switch", { name: "Avisar al llegar al 80%" }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ ...saved, alertAt80: false }));
    });
  });

  describe("Cuenta de GitHub", () => {
    it("usuario no válido no se guarda", () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      const s = section("Cuenta de GitHub");
      fireEvent.change(within(s).getByLabelText("Usuario de GitHub"), { target: { value: "-octo" } });
      fireEvent.click(within(s).getByRole("button", { name: "Guardar" }));
      expect(within(s).getByText("Usuario de GitHub no válido")).toBeTruthy();
      expect(saveSettings).not.toHaveBeenCalled();
    });

    it("guardar usuario y token (enmascarado)", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      const s = section("Cuenta de GitHub");
      expect((within(s).getByLabelText("Token personal (opcional)") as HTMLInputElement).type).toBe("password");
      fireEvent.change(within(s).getByLabelText("Usuario de GitHub"), { target: { value: "octocat" } });
      fireEvent.change(within(s).getByLabelText("Token personal (opcional)"), { target: { value: "ghp_x" } });
      fireEvent.click(within(s).getByRole("button", { name: "Guardar" }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ ...saved, githubUser: "octocat", githubToken: "ghp_x" }));
    });

    it("conectado: «Desconectar» borra usuario y token", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: { ...saved, githubUser: "octocat", githubToken: "ghp_x" } });
      const s = section("Cuenta de GitHub");
      expect(within(s).getByText("Conectado como @octocat")).toBeTruthy();
      expect(s.textContent).not.toContain("ghp_x");
      fireEvent.click(within(s).getByRole("button", { name: "Desconectar" }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ ...saved, githubUser: null, githubToken: null }));
    });
  });

  describe("Acerca de", () => {
    it("versión instalada y estado de actualización", async () => {
      backend({ "plugin:app|version": () => "2.3.1" });
      renderScreen(Settings, { settings: saved });
      const s = section("Acerca de");
      expect(await within(s).findByText("Versión 2.3.1")).toBeTruthy();
      expect(within(s).getByText("Tienes la última versión")).toBeTruthy();
    });
  });
});
