// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Settings } from "../Settings";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import type { ErrorKind, Settings as S, SourceHealth, SourcesStatus } from "../../../lib/api";
import { loadLanguage, setLang } from "../../../lib/i18n";
import { queryStore } from "../../../lib/query";
import { accentSet } from "../../../lib/accent";
import { emit } from "@tauri-apps/api/event";
import { RAINBOW, RAINBOW_CYCLE_MS, rainbowHex } from "../../../lib/rainbow";
import type { UpdaterState } from "../../../lib/updater";
import { fmt } from "../../../lib/format";
import { MAX_FILE_CHARS } from "../../../lib/settingsTransfer";

/** Sustituto del hook de actualizaciones: cada prueba fija el estado y comprueba las acciones pulsadas. */
const updater = vi.hoisted(() => ({
  state: { status: "idle" } as UpdaterState,
  install: vi.fn(),
  dismiss: vi.fn(),
  retry: vi.fn(),
}));
vi.mock("../../../lib/useUpdater", () => ({ useUpdater: () => updater }));

const saved: S = { ...SETTINGS, monthlyBudget: 250, budgets: [{ kind: "project", key: "/w/atlas-api", label: "atlas-api", monthly: 40 }], alertAt100: false, trayShowsToday: true };

beforeEach(() => {
  resetAll();
  updater.state = { status: "idle" };
  vi.clearAllMocks();
});
afterEach(() => {
  vi.useRealTimers();
  document.documentElement.removeAttribute("style");
  document.documentElement.removeAttribute("data-theme");
});

const section = (name: string) => screen.getByRole("heading", { level: 2, name }).closest("section")!;

describe("Ajustes", () => {
  describe("cada apartado en su pestaña", () => {
    const NAMES = ["Apariencia", "General", "Datos y privacidad", "Estado de las fuentes", "Cuenta de GitHub", "Presupuesto", "Copia de ajustes", "Acerca de"];
    const tabs = () => within(screen.getByRole("tablist", { name: "Secciones de ajustes" })).getAllByRole("tab");
    const tab = (name: string) => screen.getByRole("tab", { name });
    const selected = () => tabs().filter((b) => b.getAttribute("aria-selected") === "true").map((b) => b.textContent);
    const panels = () => screen.getAllByRole("tabpanel");
    const shown = () => panels().map((p) => within(p).getByRole("heading", { level: 2 }).textContent);

    it("lista vertical con las ocho pestañas en orden", () => {
      backend();
      renderScreen(Settings, { settings: saved });
      const list = screen.getByRole("tablist", { name: "Secciones de ajustes" });
      expect(list.getAttribute("aria-orientation")).toBe("vertical");
      expect(tabs().map((b) => b.textContent)).toEqual(NAMES);
      expect(tabs().every((b) => b.tagName === "BUTTON")).toBe(true);
    });

    it("sin sección pedida ni recordada abre Apariencia y solo pinta su panel", () => {
      backend();
      renderScreen(Settings, { settings: saved });
      expect(selected()).toEqual(["Apariencia"]);
      expect(shown()).toEqual(["Apariencia"]);
      expect(screen.queryByRole("heading", { level: 2, name: "Presupuesto" })).toBeNull();
    });

    it("pestaña y panel enlazados: aria-controls, aria-labelledby y tabindex itinerante", () => {
      backend();
      renderScreen(Settings, { settings: saved });
      const active = tab("Apariencia");
      const panel = panels()[0];
      expect(active.getAttribute("aria-controls")).toBe(panel.id);
      expect(panel.getAttribute("aria-labelledby")).toBe(active.id);
      expect(tabs().map((b) => b.getAttribute("tabindex"))).toEqual(["0", "-1", "-1", "-1", "-1", "-1", "-1", "-1"]);
      expect(tabs().map((b) => b.getAttribute("aria-selected"))).toEqual(["true", "false", "false", "false", "false", "false", "false", "false"]);
    });

    it("pulsar una pestaña muestra solo ese apartado y quita el anterior", () => {
      backend();
      renderScreen(Settings, { settings: saved });
      fireEvent.click(tab("Presupuesto"));
      expect(selected()).toEqual(["Presupuesto"]);
      expect(shown()).toEqual(["Presupuesto"]);
      expect(screen.queryByRole("heading", { level: 2, name: "Apariencia" })).toBeNull();
      expect(tab("Presupuesto").getAttribute("tabindex")).toBe("0");
      expect(tab("Apariencia").getAttribute("tabindex")).toBe("-1");
      expect(tab("Presupuesto").className).toContain("nav-on");
      expect(tab("Apariencia").className).not.toContain("nav-on");
    });

    it("la sección pedida al abrir (p. ej. desde un aviso) queda seleccionada", () => {
      backend();
      renderScreen(Settings, { settings: saved, section: "github" });
      expect(selected()).toEqual(["Cuenta de GitHub"]);
      expect(shown()).toEqual(["Cuenta de GitHub"]);
    });

    it("una sección desconocida abre la primera", () => {
      backend();
      renderScreen(Settings, { settings: saved, section: "no-existe" });
      expect(selected()).toEqual(["Apariencia"]);
    });

    it("si cambia la sección pedida con la pantalla abierta, cambia de pestaña", () => {
      backend();
      const { rerender, nav, saveSettings } = renderScreen(Settings, { settings: saved, section: "general" });
      expect(selected()).toEqual(["General"]);
      rerender(<Settings nav={nav} settings={saved} saveSettings={saveSettings} section="presupuesto" />);
      expect(selected()).toEqual(["Presupuesto"]);
      expect(shown()).toEqual(["Presupuesto"]);
    });

    it("si deja de pedirse una sección con la pantalla abierta, sigue en la pestaña elegida", () => {
      backend();
      const { rerender, nav, saveSettings } = renderScreen(Settings, { settings: saved, section: "general" });
      fireEvent.click(tab("Presupuesto"));
      rerender(<Settings nav={nav} settings={saved} saveSettings={saveSettings} />);
      expect(selected()).toEqual(["Presupuesto"]);
    });

    it("recuerda la última pestaña al volver sin sección pedida", () => {
      backend();
      const first = renderScreen(Settings, { settings: saved });
      fireEvent.click(tab("Copia de ajustes"));
      first.unmount();
      renderScreen(Settings, { settings: saved });
      expect(selected()).toEqual(["Copia de ajustes"]);
    });

    it("la sección pedida manda sobre la recordada", () => {
      backend();
      const first = renderScreen(Settings, { settings: saved });
      fireEvent.click(tab("Copia de ajustes"));
      first.unmount();
      renderScreen(Settings, { settings: saved, section: "acerca" });
      expect(selected()).toEqual(["Acerca de"]);
    });

    it("una sección recordada que ya no existe abre la primera", () => {
      localStorage.setItem("agentboard.settingsSection", "vieja");
      backend();
      renderScreen(Settings, { settings: saved });
      expect(selected()).toEqual(["Apariencia"]);
    });

    describe("teclado", () => {
      const key = (name: string, k: string) => fireEvent.keyDown(tab(name), { key: k });

      it("Flecha abajo pasa a la siguiente, la enfoca y la muestra", () => {
        backend();
        renderScreen(Settings, { settings: saved });
        key("Apariencia", "ArrowDown");
        expect(selected()).toEqual(["General"]);
        expect(shown()).toEqual(["General"]);
        expect(document.activeElement).toBe(tab("General"));
      });

      it("Flecha arriba pasa a la anterior", () => {
        backend();
        renderScreen(Settings, { settings: saved, section: "datos" });
        key("Datos y privacidad", "ArrowUp");
        expect(selected()).toEqual(["General"]);
        expect(document.activeElement).toBe(tab("General"));
      });

      it("Flecha arriba en la primera da la vuelta a la última", () => {
        backend();
        renderScreen(Settings, { settings: saved });
        key("Apariencia", "ArrowUp");
        expect(selected()).toEqual(["Acerca de"]);
        expect(document.activeElement).toBe(tab("Acerca de"));
      });

      it("Flecha abajo en la última da la vuelta a la primera", () => {
        backend();
        renderScreen(Settings, { settings: saved, section: "acerca" });
        key("Acerca de", "ArrowDown");
        expect(selected()).toEqual(["Apariencia"]);
      });

      it("Inicio y Fin van a la primera y a la última", () => {
        backend();
        renderScreen(Settings, { settings: saved, section: "presupuesto" });
        key("Presupuesto", "End");
        expect(selected()).toEqual(["Acerca de"]);
        key("Acerca de", "Home");
        expect(selected()).toEqual(["Apariencia"]);
        expect(document.activeElement).toBe(tab("Apariencia"));
      });

      it("las teclas de navegación no desplazan la página; otras teclas no cambian de pestaña", () => {
        backend();
        renderScreen(Settings, { settings: saved, section: "general" });
        expect(key("General", "ArrowRight")).toBe(true);
        expect(key("General", "a")).toBe(true);
        expect(selected()).toEqual(["General"]);
        expect(key("General", "ArrowDown")).toBe(false);
      });
    });
  });

  describe("Apariencia: tema", () => {
    const accent = () => document.documentElement.style.getPropertyValue("--accent");
    const themeGroup = () => within(section("Apariencia")).getByRole("radiogroup", { name: "Tema" });

    it("dos opciones con su muestra, marcada la de los ajustes", () => {
      backend();
      renderScreen(Settings, { settings: saved });
      const options = within(themeGroup()).getAllByRole("radio");
      expect(options.map((b) => b.textContent)).toEqual(["Gris piedra", "Oscuro"]);
      expect(options.map((b) => b.getAttribute("aria-checked"))).toEqual(["false", "true"]);
      expect(options.every((b) => b.querySelector(".theme-swatch"))).toBe(true);
    });

    it("elegir «Gris piedra» lo aplica al momento, reajusta el acento a ese fondo y lo guarda", () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      fireEvent.click(within(themeGroup()).getByRole("radio", { name: "Gris piedra" }));
      expect(document.documentElement.getAttribute("data-theme")).toBe("piedra");
      expect(accent()).toBe(accentSet(saved.accent, "piedra").accent);
      expect(within(themeGroup()).getByRole("radio", { name: "Gris piedra" }).getAttribute("aria-checked")).toBe("true");
      expect(saveSettings).toHaveBeenCalledTimes(1);
      expect(saveSettings.mock.calls[0][0]).toEqual({ theme: "piedra" });
      expect(screen.getByText(/para llegar a contraste AA/)).toBeTruthy();
    });

    it("con gris piedra, un preajuste se ajusta a su fondo; volver a «Oscuro» lo deja como siempre", () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: { ...saved, theme: "piedra" } });
      fireEvent.click(within(section("Apariencia")).getByRole("button", { name: "Azul" }));
      expect(accent()).toBe(accentSet("#5b9cf5", "piedra").accent);
      expect(accent()).not.toBe("#5b9cf5");
      fireEvent.click(within(themeGroup()).getByRole("radio", { name: "Oscuro" }));
      expect(document.documentElement.getAttribute("data-theme")).toBe("oscuro");
      expect(accent()).toBe("#5b9cf5");
      expect(saveSettings).toHaveBeenCalledWith({ theme: "oscuro" });
    });

    it("«Restablecer» con gris piedra vuelve al blanco y lo guarda", async () => {
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: { ...saved, theme: "piedra", accent: "#57c785" } });
      fireEvent.click(screen.getByRole("button", { name: "Restablecer" }));
      expect([accent(), document.documentElement.style.getPropertyValue("--accent-ink")]).toEqual(["#ffffff", "#2f3136"]);
      expect((screen.getByLabelText("Color personalizado (HEX)") as HTMLInputElement).value).toBe("#ffffff");
      await act(async () => vi.advanceTimersByTime(500));
      expect(saveSettings.mock.calls.at(-1)![0]).toEqual({ accent: "#ffffff" });
    });

    it("«Restablecer» sigue al tema elegido en el momento: blanco tras pasar a piedra, naranja tras volver a oscuro", () => {
      backend();
      renderScreen(Settings, { settings: { ...saved, accent: "#57c785" } });
      fireEvent.click(within(themeGroup()).getByRole("radio", { name: "Gris piedra" }));
      fireEvent.click(screen.getByRole("button", { name: "Restablecer" }));
      expect(accent()).toBe("#ffffff");
      fireEvent.click(within(themeGroup()).getByRole("radio", { name: "Oscuro" }));
      fireEvent.click(screen.getByRole("button", { name: "Restablecer" }));
      expect(accent()).toBe("#f2a33a");
    });

    it("el arcoíris sigue en marcha al cambiar de tema", async () => {
      vi.useFakeTimers();
      vi.setSystemTime(0);
      backend();
      renderScreen(Settings, { settings: { ...saved, accent: RAINBOW } });
      fireEvent.click(within(themeGroup()).getByRole("radio", { name: "Gris piedra" }));
      expect(accent()).toBe(accentSet(rainbowHex(0), "piedra").accent);
      await act(async () => vi.advanceTimersByTime(RAINBOW_CYCLE_MS / 2));
      expect(accent()).toBe(accentSet(rainbowHex(RAINBOW_CYCLE_MS / 2), "piedra").accent);
    });
  });

  describe("Apariencia", () => {
    it("un preajuste se aplica al momento y envía solo el acento tras el debounce", async () => {
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      fireEvent.click(within(section("Apariencia")).getByRole("button", { name: "Verde" }));
      expect(document.documentElement.style.getPropertyValue("--accent")).toBe("#57c785");
      expect(saveSettings).not.toHaveBeenCalled();
      await act(async () => vi.advanceTimersByTime(500));
      expect(saveSettings).toHaveBeenCalledTimes(1);
      expect(saveSettings.mock.calls[0][0]).toEqual({ accent: "#57c785" });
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

    it("«Arcoíris»: tras los colores, recorre el círculo poco a poco, se guarda y otro color lo deja", async () => {
      vi.useFakeTimers();
      vi.setSystemTime(0);
      backend();
      const { saveSettings } = renderScreen(Settings, { settings: saved });
      const s = section("Apariencia");
      const buttons = within(within(s).getByRole("group", { name: "Colores predefinidos" })).getAllByRole("button");
      const rainbow = within(s).getByRole("button", { name: "Arcoíris" });
      expect(buttons.at(-1)).toBe(rainbow);
      expect(buttons).toHaveLength(10);
      expect(rainbow.querySelector(".preset-swatch-rainbow")).toBeTruthy();
      expect(within(s).queryByText("El acento recorre todos los colores poco a poco")).toBeNull();

      fireEvent.click(rainbow);
      const accent = () => document.documentElement.style.getPropertyValue("--accent");
      expect(rainbow.getAttribute("aria-pressed")).toBe("true");
      expect(accent()).toBe(accentSet(rainbowHex(0)).accent);
      expect(within(s).getByText("El acento recorre todos los colores poco a poco")).toBeTruthy();
      expect((screen.getByLabelText("Color personalizado (HEX)") as HTMLInputElement).value).toBe(saved.accent);
      await act(async () => vi.advanceTimersByTime(RAINBOW_CYCLE_MS / 2));
      expect(accent()).toBe(accentSet(rainbowHex(RAINBOW_CYCLE_MS / 2)).accent);
      expect(saveSettings).toHaveBeenCalledTimes(1);
      expect(saveSettings.mock.calls[0][0]).toEqual({ accent: RAINBOW });

      fireEvent.click(within(s).getByRole("button", { name: "Verde" }));
      expect(rainbow.getAttribute("aria-pressed")).toBe("false");
      await act(async () => vi.advanceTimersByTime(60_000));
      expect(accent()).toBe("#57c785");
    });

    it("elegir «Arcoíris» con un HEX inválido escrito vuelve al último color válido y quita el aviso", () => {
      vi.useFakeTimers();
      backend();
      renderScreen(Settings, { settings: { ...saved, accent: "#57c785" } });
      const input = screen.getByLabelText("Color personalizado (HEX)") as HTMLInputElement;
      fireEvent.change(input, { target: { value: "#3b4bd8" } });
      fireEvent.change(input, { target: { value: "#12" } });
      fireEvent.click(screen.getByRole("button", { name: "Arcoíris" }));
      expect(input.value).toBe("#3b4bd8");
      expect(input.getAttribute("aria-invalid")).toBe("false");
      expect(screen.queryByText("Escribe un color en formato #RRGGBB.")).toBeNull();
    });

    it("con «rainbow» guardado, un HEX inválido y volver a «Arcoíris» deja el campo vacío", () => {
      vi.useFakeTimers();
      backend();
      renderScreen(Settings, { settings: { ...saved, accent: RAINBOW } });
      const input = screen.getByLabelText("Color personalizado (HEX)") as HTMLInputElement;
      fireEvent.change(input, { target: { value: "#zz" } });
      fireEvent.click(screen.getByRole("button", { name: "Arcoíris" }));
      expect(input.value).toBe("");
      expect(input.getAttribute("aria-invalid")).toBe("false");
    });

    it("con «rainbow» guardado aparece marcado, y «Restablecer» vuelve al acento por defecto", () => {
      backend();
      renderScreen(Settings, { settings: { ...saved, accent: RAINBOW } });
      const rainbow = screen.getByRole("button", { name: "Arcoíris" });
      expect(rainbow.getAttribute("aria-pressed")).toBe("true");
      expect((screen.getByLabelText("Color personalizado (HEX)") as HTMLInputElement).value).toBe("");
      fireEvent.click(screen.getByRole("button", { name: "Restablecer" }));
      expect(rainbow.getAttribute("aria-pressed")).toBe("false");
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
      const { saveSettings } = renderScreen(Settings, { section: "general", settings: { ...saved, language: "system" } });
      const radios = within(section("General")).getAllByRole("radio");
      expect(radios.map((r) => r.textContent)).toEqual(["Español", "English", "Português", "Français"]);
      expect(radios.find((r) => r.getAttribute("aria-checked") === "true")!.textContent).toBe("English");
      fireEvent.click(radios[3]);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ language: "fr" }));
    });
  });

  describe("Datos y privacidad", () => {
    it("carpetas detectadas y reconstruir con confirmación", async () => {
      const calls = backend({
        list_agents: () => [{ id: "claude-code", name: "Claude Code", logRoot: "~/.claude/projects", costUsd: 0, calls: 0 }],
        get_data_info: () => ({ firstTs: 1, calls: 1, watchedFiles: 212, lastScan: 1 }),
        rebuild_cache: () => null,
      });
      renderScreen(Settings, { section: "datos", settings: saved });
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

    describe("estado de la reconstrucción", () => {
      const rebuildButton = () => within(section("Datos y privacidad")).getByRole("button", { name: /^Reconstru/ });
      const confirmRebuild = async () => {
        fireEvent.click(rebuildButton());
        fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Reconstruir" }));
      };

      it("«Reconstruyendo…» con el botón desactivado hasta que el backend avisa de que terminó", async () => {
        const calls = backend({ rebuild_status: () => ({ state: "idle" }), rebuild_cache: () => null });
        renderScreen(Settings, { section: "datos", settings: saved });
        await waitFor(() => expect(calls.some((c) => c.cmd === "rebuild_status")).toBe(true));
        expect((rebuildButton() as HTMLButtonElement).disabled).toBe(false);
        await confirmRebuild();
        expect(rebuildButton().textContent).toBe("Reconstruyendo…");
        expect((rebuildButton() as HTMLButtonElement).disabled).toBe(true);
        await act(() => emit("rebuild://status", { state: "done" }));
        expect(rebuildButton().textContent).toBe("Reconstruir caché…");
        expect((rebuildButton() as HTMLButtonElement).disabled).toBe(false);
        expect(calls.filter((c) => c.cmd === "rebuild_cache")).toHaveLength(1);
      });

      it("la consulta inicial que llega tarde no pisa la reconstrucción ya pedida", async () => {
        let answer: (s: unknown) => void = () => {};
        const calls = backend({ rebuild_status: () => new Promise((r) => (answer = r)), rebuild_cache: () => null });
        renderScreen(Settings, { section: "datos", settings: saved });
        await waitFor(() => expect(calls.some((c) => c.cmd === "rebuild_status")).toBe(true));
        await confirmRebuild();
        await act(async () => answer({ state: "idle" }));
        expect(rebuildButton().textContent).toBe("Reconstruyendo…");
      });

      it("al abrir Ajustes con una reconstrucción en curso, se ve en curso", async () => {
        backend({ rebuild_status: () => ({ state: "running" }) });
        renderScreen(Settings, { section: "datos", settings: saved });
        await waitFor(() => expect(rebuildButton().textContent).toBe("Reconstruyendo…"));
        expect((rebuildButton() as HTMLButtonElement).disabled).toBe(true);
      });

      it("si el comando falla muestra el error y deja reintentar sin volver a confirmar", async () => {
        let fail = true;
        const calls = backend({
          rebuild_status: () => ({ state: "idle" }),
          rebuild_cache: () => {
            if (fail) throw "el hilo de ingesta no está en marcha";
            return null;
          },
        });
        renderScreen(Settings, { section: "datos", settings: saved });
        await confirmRebuild();
        const alert = await screen.findByRole("alert");
        expect(alert.textContent).toBe("No se pudo reconstruir la caché: el hilo de ingesta no está en marcha");
        expect((rebuildButton() as HTMLButtonElement).disabled).toBe(false);
        fail = false;
        fireEvent.click(screen.getByRole("button", { name: "Reintentar" }));
        expect(screen.queryByRole("dialog")).toBeNull();
        await waitFor(() => expect(calls.filter((c) => c.cmd === "rebuild_cache")).toHaveLength(2));
        expect(screen.queryByRole("alert")).toBeNull();
        expect(rebuildButton().textContent).toBe("Reconstruyendo…");
      });

      it("si falla la relectura, el aviso del backend trae el error", async () => {
        backend({ rebuild_status: () => ({ state: "idle" }), rebuild_cache: () => null });
        renderScreen(Settings, { section: "datos", settings: saved });
        await confirmRebuild();
        await act(() => emit("rebuild://status", { state: "failed", error: "falló el escaneo: sin disco" }));
        expect(screen.getByRole("alert").textContent).toBe("No se pudo reconstruir la caché: falló el escaneo: sin disco");
        expect(rebuildButton().textContent).toBe("Reconstruir caché…");
      });
    });

    it("conservar el historial: interruptor desactivado por defecto con su explicación, y guarda", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "datos", settings: saved });
      const s = section("Datos y privacidad");
      const toggle = within(s).getByRole("switch", { name: /Conservar el historial/ });
      expect(toggle.getAttribute("aria-checked")).toBe("false");
      expect(within(s).getByText(/«Reconstruir caché» lo borra/)).toBeTruthy();
      fireEvent.click(toggle);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ keepHistory: true }));
    });

    it("reconstruir avisa de que se pierde el historial conservado solo si la opción está activa", async () => {
      const opts = {
        list_agents: () => [],
        get_data_info: () => ({ firstTs: 1, calls: 1, watchedFiles: 3, lastScan: 1 }),
      };
      const warning = /se perderá lo conservado de logs que ya no existen/;
      backend(opts);
      const off = renderScreen(Settings, { section: "datos", settings: saved });
      fireEvent.click(within(section("Datos y privacidad")).getByRole("button", { name: "Reconstruir caché…" }));
      expect((await screen.findByRole("dialog")).textContent).not.toMatch(warning);
      off.unmount();
      backend(opts);
      renderScreen(Settings, { section: "datos", settings: { ...saved, keepHistory: true } });
      fireEvent.click(within(section("Datos y privacidad")).getByRole("button", { name: "Reconstruir caché…" }));
      expect((await screen.findByRole("dialog")).textContent).toMatch(warning);
    });

    it("modo solo en memoria", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "datos", settings: saved });
      fireEvent.click(within(section("Datos y privacidad")).getByRole("switch", { name: /Solo en memoria/ }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ memoryOnly: true }));
    });
  });

  describe("Presupuesto", () => {
    it("valor no válido: error bajo el campo y no guarda; vaciar guarda null", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "presupuesto", settings: { ...saved, dailyBudget: 15 } });
      const daily = within(section("Presupuesto")).getByLabelText("Presupuesto diario (USD)");
      fireEvent.change(daily, { target: { value: "-3" } });
      fireEvent.blur(daily);
      expect(screen.getByText("Escribe un importe en USD mayor que 0.")).toBeTruthy();
      expect(saveSettings).not.toHaveBeenCalled();
      fireEvent.change(daily, { target: { value: "" } });
      fireEvent.blur(daily);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ dailyBudget: null }));
    });

    it("cambiar el mensual conserva los presupuestos por proyecto", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "presupuesto", settings: saved });
      const monthly = within(section("Presupuesto")).getByLabelText("Presupuesto mensual (USD)");
      fireEvent.change(monthly, { target: { value: "300" } });
      fireEvent.blur(monthly);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ monthlyBudget: 300 }));
    });

    it("aviso al 80 %", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "presupuesto", settings: saved });
      fireEvent.click(within(section("Presupuesto")).getByRole("switch", { name: "Avisar al llegar al 80%" }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ alertAt80: false }));
    });

    it("gasto de hoy en la bandeja: refleja el ajuste y lo guarda", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "presupuesto", settings: saved });
      const toggle = within(section("Presupuesto")).getByRole("switch", { name: "Mostrar el gasto de hoy en la bandeja" });
      expect(toggle.getAttribute("aria-checked")).toBe("true");
      fireEvent.click(toggle);
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ trayShowsToday: false }));
    });
  });

  describe("Copia de ajustes", () => {
    const file = (settings: Record<string, unknown>) => JSON.stringify({ format: "agentboard-settings", version: 1, settings });
    const box = () => within(section("Copia de ajustes"));
    const paste = (text: string) => {
      fireEvent.change(box().getByLabelText("Contenido del archivo de ajustes"), { target: { value: text } });
      fireEvent.click(box().getByRole("button", { name: "Revisar" }));
    };

    it("copia un JSON sin GitHub, caché ni presupuestos por proyecto", async () => {
      const writeText = vi.fn().mockResolvedValue(undefined);
      Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
      backend();
      renderScreen(Settings, { section: "copia", settings: { ...saved, githubUser: "octocat", githubEmails: ["yo@x.com"] } });
      fireEvent.click(box().getByRole("button", { name: "Copiar ajustes" }));
      expect(await box().findByText("Ajustes copiados")).toBeTruthy();
      const out = JSON.parse(writeText.mock.calls[0][0] as string);
      expect(out.format).toBe("agentboard-settings");
      expect(out.settings.monthlyBudget).toBe(250);
      expect(out.settings.budgets).toEqual([]);
      expect(JSON.stringify(out)).not.toMatch(/octocat|yo@x.com|memoryOnly|keepHistory/);
    });

    it("con el interruptor incluye los presupuestos por proyecto", async () => {
      const writeText = vi.fn().mockResolvedValue(undefined);
      Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
      backend();
      renderScreen(Settings, { section: "copia", settings: saved });
      fireEvent.click(box().getByRole("switch", { name: /Incluir presupuestos por proyecto/ }));
      fireEvent.click(box().getByRole("button", { name: "Copiar ajustes" }));
      await box().findByText("Ajustes copiados");
      expect(JSON.parse(writeText.mock.calls[0][0] as string).settings.budgets).toEqual(saved.budgets);
    });

    it("un archivo inválido muestra el error y no abre la vista previa ni guarda", () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "copia", settings: saved });
      paste(file({ language: "de" }));
      expect(box().getByRole("alert").textContent).toBe("El valor de «language» no es válido.");
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(saveSettings).not.toHaveBeenCalled();
    });

    it("vista previa y aplicación: conserva los presupuestos por proyecto de este equipo", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "copia", settings: saved });
      paste(file({ language: "en", monthlyBudget: 90, budgets: [{ kind: "project", key: "/otro/p", label: "p", monthly: 5 }, { kind: "agent", key: "codex", label: "Codex", monthly: 20 }] }));
      const dialog = await screen.findByRole("dialog", { name: "Importar ajustes" });
      expect(within(dialog).getByText("$90.00")).toBeTruthy();
      expect(saveSettings).not.toHaveBeenCalled();
      fireEvent.click(within(dialog).getByRole("button", { name: "Importar" }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ language: "en", monthlyBudget: 90, budgets: [saved.budgets[0], { kind: "agent", key: "codex", label: "Codex", monthly: 20 }] }));
      expect(await box().findByText("Ajustes importados")).toBeTruthy();
    });

    it("con el interruptor aplica también los presupuestos por proyecto del archivo", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "copia", settings: saved });
      const projectBudget = { kind: "project", key: "/otro/p", label: "p", monthly: 5 };
      paste(file({ budgets: [projectBudget] }));
      const dialog = await screen.findByRole("dialog", { name: "Importar ajustes" });
      fireEvent.click(within(dialog).getByRole("switch", { name: /Aplicar también los presupuestos por proyecto/ }));
      fireEvent.click(within(dialog).getByRole("button", { name: "Importar" }));
      await waitFor(() => expect(saveSettings).toHaveBeenCalledWith({ budgets: [projectBudget] }));
    });

    it("si el guardado falla lo dice y no da la importación por hecha", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "copia", settings: saved });
      saveSettings.mockRejectedValueOnce("disco lleno");
      paste(file({ language: "en" }));
      fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Importar" }));
      expect((await box().findByRole("alert")).textContent).toBe("No se pudieron guardar los ajustes: disco lleno");
      expect(box().queryByText("Ajustes importados")).toBeNull();
    });

    it("la vista previa nombra el arcoíris en vez de mostrar su valor interno", async () => {
      backend();
      renderScreen(Settings, { section: "copia", settings: saved });
      paste(file({ accent: RAINBOW }));
      const dialog = await screen.findByRole("dialog", { name: "Importar ajustes" });
      expect(within(dialog).getByText("Arcoíris")).toBeTruthy();
      expect(within(dialog).queryByText(RAINBOW)).toBeNull();
    });

    it("la vista previa muestra un acento hex tal cual", async () => {
      backend();
      renderScreen(Settings, { section: "copia", settings: saved });
      paste(file({ accent: "#12ab34" }));
      const dialog = await screen.findByRole("dialog", { name: "Importar ajustes" });
      expect(within(dialog).getByText("#12ab34")).toBeTruthy();
      expect(within(dialog).queryByText("Arcoíris")).toBeNull();
    });

    it("rechaza un archivo demasiado grande sin llegar a leerlo", async () => {
      backend();
      renderScreen(Settings, { section: "copia", settings: saved });
      const text = vi.fn().mockResolvedValue(file({ language: "en" }));
      const big = { name: "enorme.json", size: MAX_FILE_CHARS + 1, text };
      fireEvent.change(box().getByLabelText("Elegir archivo…"), { target: { files: [big] } });
      expect((await box().findByRole("alert")).textContent).toBe("El archivo es demasiado grande.");
      expect(text).not.toHaveBeenCalled();
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("«Descargar archivo» guarda donde se elige en el diálogo del sistema y dice dónde", async () => {
      const calls = backend({ export_settings_file: () => "/home/yo/Documentos/mis-ajustes.json" });
      renderScreen(Settings, { section: "copia", settings: { ...saved, githubUser: "octocat" } });
      fireEvent.click(box().getByRole("button", { name: "Descargar archivo" }));
      expect(await box().findByText("Guardado en /home/yo/Documentos/mis-ajustes.json")).toBeTruthy();
      const call = calls.find((c) => c.cmd === "export_settings_file")!;
      const out = JSON.parse(call.args.contents as string);
      expect(out.format).toBe("agentboard-settings");
      expect(call.args.contents).not.toContain("octocat");
    });

    it("cancelar el diálogo de guardar no muestra nada", async () => {
      const calls = backend({ export_settings_file: () => null });
      renderScreen(Settings, { section: "copia", settings: saved });
      fireEvent.click(box().getByRole("button", { name: "Descargar archivo" }));
      await waitFor(() => expect(calls.some((c) => c.cmd === "export_settings_file")).toBe(true));
      await act(async () => {});
      expect(box().queryByRole("status")).toBeNull();
      expect(box().queryByRole("alert")).toBeNull();
    });

    it("si no se puede guardar el archivo lo dice", async () => {
      backend({ export_settings_file: () => { throw "sin permiso"; } });
      renderScreen(Settings, { section: "copia", settings: saved });
      fireEvent.click(box().getByRole("button", { name: "Descargar archivo" }));
      expect((await box().findByRole("alert")).textContent).toBe("No se pudo guardar el archivo: sin permiso");
    });

    it("cancelar la vista previa no guarda nada", async () => {
      backend();
      const { saveSettings } = renderScreen(Settings, { section: "copia", settings: saved });
      paste(file({ language: "en" }));
      fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Cancelar" }));
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(saveSettings).not.toHaveBeenCalled();
    });
  });

  describe("Cuenta de GitHub", () => {
    const CODE = { userCode: "WDJB-MJHT", verificationUri: "https://github.com/login/device" };
    const ACCOUNT = { login: "octocat", emails: ["yo@x.com"] };
    /** Backend sin cuenta cuya espera de autorización termina cuando el test lo decide. */
    function disconnected(over: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
      const wait: { ok: (v: unknown) => void; fail: (e: unknown) => void }[] = [];
      const calls = backend({
        github_account: () => null,
        github_login_start: () => ({ ...CODE, expiresAt: Date.now() + 900_000 }),
        github_login_wait: () => new Promise((ok, fail) => wait.push({ ok, fail })),
        ...over,
      });
      renderScreen(Settings, { section: "github", settings: saved });
      return { calls, wait };
    }
    const gh = () => section("Cuenta de GitHub");
    const connectButton = () => within(gh()).findByRole("button", { name: "Conectar con GitHub" });
    const startLogin = async () => {
      fireEvent.click(await connectButton());
      return within(gh()).findByText("WDJB-MJHT");
    };

    it("desconectado: explicación y «Conectar con GitHub» con el icono, sin campos de usuario ni token", async () => {
      disconnected();
      const button = await connectButton();
      expect(button.querySelector("svg[aria-hidden='true']")).toBeTruthy();
      expect(within(gh()).queryAllByRole("textbox")).toHaveLength(0);
      expect(gh().querySelector("input")).toBeNull();
      expect(gh().textContent).not.toMatch(/token/i);
    });

    it("esperando: código en grande, «Copiar» lo copia y dice «Copiado», «Abrir GitHub» abre la verificación", async () => {
      const writeText = vi.fn(async () => {});
      Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
      const { calls } = disconnected();
      const code = await startLogin();
      expect(code.classList.contains("gh-user-code")).toBe(true);
      fireEvent.click(within(gh()).getByRole("button", { name: "Copiar" }));
      expect(writeText).toHaveBeenCalledWith("WDJB-MJHT");
      expect(await within(gh()).findByRole("button", { name: "Copiado" })).toBeTruthy();
      fireEvent.click(within(gh()).getByRole("button", { name: "Abrir GitHub" }));
      await waitFor(() => expect(calls).toContainEqual({ cmd: "github_open", args: { target: "device" } }));
    });

    it("cuenta atrás en minutos y segundos: 13:59 tras 61 s", async () => {
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
      disconnected();
      await startLogin();
      expect(within(gh()).getByText("15:00")).toBeTruthy();
      act(() => vi.advanceTimersByTime(61_000));
      expect(within(gh()).getByText("13:59")).toBeTruthy();
    });

    it("«Cancelar» cancela y vuelve a desconectado sin mensaje", async () => {
      const { calls, wait } = disconnected();
      await startLogin();
      fireEvent.click(within(gh()).getByRole("button", { name: "Cancelar" }));
      await connectButton();
      expect(calls.some((c) => c.cmd === "github_login_cancel")).toBe(true);
      await act(async () => wait[0].fail("cancelled"));
      expect(within(gh()).queryByRole("alert")).toBeNull();
      expect(within(gh()).getByRole("button", { name: "Conectar con GitHub" })).toBeTruthy();
    });

    it.each([
      ["expired", "El código ha caducado"],
      ["denied", "Has denegado el acceso en GitHub"],
      ["offline", "Sin conexión con GitHub"],
      ["keychain", "No se pudo acceder al almacén de credenciales del sistema"],
      ["unexpected", "No se pudo conectar con GitHub"],
      ["algo raro", "No se pudo conectar con GitHub"],
    ])("error %s: «%s» con «Reintentar», que inicia otra vez", async (error, text) => {
      const { calls, wait } = disconnected();
      await startLogin();
      await act(async () => wait[0].fail(error));
      expect(within(gh()).getByRole("alert").textContent).toContain(text);
      fireEvent.click(within(gh()).getByRole("button", { name: "Reintentar" }));
      expect(await within(gh()).findByText("WDJB-MJHT")).toBeTruthy();
      expect(calls.filter((c) => c.cmd === "github_login_start")).toHaveLength(2);
    });

    it("si no se puede pedir el código se muestra el error", async () => {
      disconnected({
        github_login_start: () => {
          throw "offline";
        },
      });
      fireEvent.click(await connectButton());
      expect((await within(gh()).findByRole("alert")).textContent).toContain("Sin conexión con GitHub");
    });

    it("al autorizar queda conectado con su perfil", async () => {
      const { calls, wait } = disconnected();
      await startLogin();
      await act(async () => wait[0].ok(ACCOUNT));
      expect(await within(gh()).findByText("@octocat")).toBeTruthy();
      // El Resumen y Git vuelven a leer la cuenta.
      await waitFor(() => expect(calls.filter((c) => c.cmd === "github_account")).toHaveLength(2));
      expect(within(gh()).getByRole("button", { name: "Desconectar" })).toBeTruthy();
    });

    it("conectado: avatar, nombre, @login con el icono y «Desconectar»", async () => {
      backend();
      renderScreen(Settings, { section: "github", settings: saved });
      const login = await within(gh()).findByText("@octocat");
      expect(login.closest(".gh-login")!.querySelector("svg[aria-hidden='true']")).toBeTruthy();
      expect(await within(gh()).findByText("Lucía Ferrer")).toBeTruthy();
      expect(within(gh()).getByRole("img", { name: "octocat" })).toBeTruthy();
      expect(within(gh()).getByRole("button", { name: "Desconectar" })).toBeTruthy();
    });

    it("«Desconectar» desconecta y ofrece revocar el acceso en GitHub", async () => {
      let account: typeof ACCOUNT | null = ACCOUNT;
      const calls = backend({
        github_account: () => account,
        github_logout: () => {
          account = null;
          return { revokeUrl: "https://github.com/settings/connections/applications/x" };
        },
      });
      renderScreen(Settings, { section: "github", settings: saved });
      fireEvent.click(await within(gh()).findByRole("button", { name: "Desconectar" }));
      const revoke = await within(gh()).findByRole("button", { name: "Revocar el acceso en GitHub" });
      expect(calls.some((c) => c.cmd === "github_logout")).toBe(true);
      expect(within(gh()).getByRole("button", { name: "Conectar con GitHub" })).toBeTruthy();
      await waitFor(() => expect(calls.filter((c) => c.cmd === "github_account")).toHaveLength(2));
      fireEvent.click(revoke);
      await waitFor(() => expect(calls).toContainEqual({ cmd: "github_open", args: { target: "revoke" } }));
    });

    it("si el almacén falla al desconectar se muestra el error y sigue conectada", async () => {
      backend({
        github_logout: () => {
          throw "keychain";
        },
      });
      renderScreen(Settings, { section: "github", settings: saved });
      fireEvent.click(await within(gh()).findByRole("button", { name: "Desconectar" }));
      expect((await within(gh()).findByRole("alert")).textContent).toContain("No se pudo acceder al almacén de credenciales del sistema");
      expect(within(gh()).getByText("@octocat")).toBeTruthy();
    });
  });

  describe("Estado de las fuentes", () => {
    const src = (over: Partial<SourceHealth>): SourceHealth => ({
      id: "claude-code", name: "Claude Code", health: "ok", lastScan: Date.now() - 120_000, files: 184, errors: 0, unreadable: 0, lastError: null, ...over,
    });
    const status = (sources: SourceHealth[], watcher: SourcesStatus["watcher"] = { state: "active" }): SourcesStatus => ({ sources, watcher });
    const fuentes = () => section("Estado de las fuentes");
    const rowOf = async (name: string) => (await within(fuentes()).findByRole("cell", { name })).closest("tr")!;
    const cells = (tr: HTMLElement) => within(tr).getAllByRole("cell").map((c) => c.textContent);

    it("una fila por proveedor con estado, última lectura, archivos y errores", async () => {
      backend({
        sources_status: () =>
          status([
            src({}),
            src({ id: "opencode", name: "OpenCode", health: "warning", files: 3, errors: 2, unreadable: 1, lastError: "database" }),
            src({ id: "gemini", name: "Gemini CLI", health: "empty", files: 0 }),
          ]),
      });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      expect(cells(await rowOf("Claude Code"))).toEqual(["Claude Code", "OK", "hace 2 min", "184", "0"]);
      expect(within(fuentes()).getAllByRole("columnheader").map((c) => c.textContent)).toEqual(["Fuente", "Estado", "Última lectura", "Archivos", "Errores"]);
      expect(cells(await rowOf("OpenCode"))).toEqual(["OpenCode", "Con avisos", "hace 2 min", "3", "2"]);
      expect(cells(await rowOf("Gemini CLI"))).toEqual(["Gemini CLI", "Sin datos", "hace 2 min", "0", "0"]);
    });

    it("los avisos dicen qué pasó con mensajes genéricos", async () => {
      backend({ sources_status: () => status([src({ health: "warning", errors: 1, unreadable: 2, lastError: "permissionDenied" })]) });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      const warn = within(await rowOf("Claude Code")).getByText("Con avisos");
      expect(warn.className).toContain("warn-text");
      expect(warn.getAttribute("title")).toBe("2 carpetas no se pudieron leer · Último error: permiso denegado");
    });

    it("cada tipo de error tiene su mensaje y una sola carpeta va en singular", async () => {
      const kinds = { notFound: "archivo no encontrado", permissionDenied: "permiso denegado", invalidData: "datos no válidos", database: "base de datos ilegible", io: "error de lectura", other: "error desconocido" } as const;
      backend({
        sources_status: () => status(Object.keys(kinds).map((k) => src({ id: k, name: k, health: "warning", errors: 1, lastError: k as ErrorKind }))),
      });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      for (const [k, text] of Object.entries(kinds)) {
        expect(within(await rowOf(k)).getByText("Con avisos").getAttribute("title")).toBe(`Último error: ${text}`);
      }
      cleanup();
      queryStore.clear();
      backend({ sources_status: () => status([src({ health: "warning", unreadable: 1 })]) });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      expect(within(await rowOf("Claude Code")).getByText("Con avisos").getAttribute("title")).toBe("1 carpeta no se pudo leer");
    });

    it("sin escaneo completo aún: «Leyendo…» y última lectura vacía", async () => {
      backend({ sources_status: () => status([src({ health: "pending", lastScan: null, files: 0 })]) });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      expect(cells(await rowOf("Claude Code"))).toEqual(["Claude Code", "Leyendo…", "—", "0", "0"]);
    });

    it("estado del vigilante: activo, arrancando, detenido o con fallo", async () => {
      const cases: [SourcesStatus["watcher"], string, boolean][] = [
        [{ state: "active" }, "Vigilante en vivo: activo", false],
        [{ state: "starting" }, "Vigilante en vivo: arrancando…", false],
        [{ state: "stopped" }, "Vigilante en vivo: detenido; los cambios se verán al volver a escanear", true],
        [{ state: "failed", error: "permissionDenied" }, "Vigilante en vivo: no se pudo iniciar (permiso denegado); los cambios se verán al volver a escanear", true],
      ];
      for (const [watcher, text, warn] of cases) {
        cleanup();
        queryStore.clear();
        backend({ sources_status: () => status([src({})], watcher) });
        renderScreen(Settings, { section: "fuentes", settings: saved });
        const el = await within(fuentes()).findByText(text);
        expect(el.className.includes("warn-text")).toBe(warn);
      }
    });

    it("cargando y sin fuentes", async () => {
      let answer: (s: SourcesStatus) => void = () => undefined;
      backend({ sources_status: () => new Promise<SourcesStatus>((r) => (answer = r)) });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      expect(within(fuentes()).getByText("Cargando…")).toBeTruthy();
      act(() => answer(status([])));
      expect(await within(fuentes()).findByText("No hay fuentes de datos configuradas.")).toBeTruthy();
      expect(within(fuentes()).queryByRole("table")).toBeNull();
    });

    it("«Volver a escanear» lanza un escaneo completo, no una reconstrucción", async () => {
      const calls = backend({ sources_status: () => status([src({})]) });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      await rowOf("Claude Code");
      fireEvent.click(within(fuentes()).getByRole("button", { name: "Volver a escanear" }));
      await waitFor(() => expect(calls.some((c) => c.cmd === "rescan_sources")).toBe(true));
      expect(calls.some((c) => c.cmd === "rebuild_cache")).toBe(false);
    });

    it("el botón queda desactivado mientras se encola el escaneo", async () => {
      let done: () => void = () => undefined;
      backend({ sources_status: () => status([src({})]), rescan_sources: () => new Promise<null>((r) => (done = () => r(null))) });
      renderScreen(Settings, { section: "fuentes", settings: saved });
      await rowOf("Claude Code");
      const button = within(fuentes()).getByRole("button", { name: "Volver a escanear" }) as HTMLButtonElement;
      fireEvent.click(button);
      expect(button.disabled).toBe(true);
      await act(async () => done());
      await waitFor(() => expect(button.disabled).toBe(false));
    });

    it("no muestra rutas ni carpetas de logs, solo nombres y cifras", async () => {
      backend();
      renderScreen(Settings, { section: "fuentes", settings: saved });
      await rowOf("Claude Code");
      expect(fuentes().textContent).not.toMatch(/[/\\]/);
    });

    it("en inglés", async () => {
      await loadLanguage("en");
      setLang("en");
      backend({ sources_status: () => status([src({ health: "warning", errors: 1, lastError: "notFound" })]) });
      renderScreen(Settings, { section: "fuentes", settings: { ...saved, language: "en" } });
      const s = screen.getByRole("heading", { level: 2, name: "Source status" }).closest("section")!;
      expect(await within(s).findByText("With warnings")).toBeTruthy();
      expect(within(s).getByRole("button", { name: "Scan again" })).toBeTruthy();
    });
  });

  describe("Acerca de", () => {
    const about = async (state: UpdaterState) => {
      updater.state = state;
      backend({ "plugin:app|version": () => "2.0.9" });
      renderScreen(Settings, { section: "acerca", settings: saved });
      const s = section("Acerca de");
      expect(await within(s).findByText("Versión 2.0.9")).toBeTruthy();
      return s;
    };

    it("sin comprobar (desarrollo o navegador) no dice nada de actualizaciones", async () => {
      const s = await about({ status: "idle" });
      expect(within(s).queryByText("Tienes la última versión")).toBeNull();
      expect(within(s).queryByRole("button")).toBeNull();
    });

    it("mientras comprueba: buscando actualizaciones", async () => {
      const s = await about({ status: "checking" });
      expect(within(s).getByText("Buscando actualizaciones…")).toBeTruthy();
      expect(within(s).queryByText("Tienes la última versión")).toBeNull();
    });

    it("comprobado sin versión nueva: la última versión", async () => {
      const s = await about({ status: "upToDate" });
      expect(within(s).getByText("Tienes la última versión")).toBeTruthy();
    });

    it("si falla la comprobación ofrece buscar de nuevo", async () => {
      const s = await about({ status: "error" });
      expect(within(s).getByText("No se pudo comprobar si hay actualizaciones")).toBeTruthy();
      expect(within(s).queryByText("Tienes la última versión")).toBeNull();
      fireEvent.click(within(s).getByRole("button", { name: "Buscar de nuevo" }));
      expect(updater.retry).toHaveBeenCalledTimes(1);
    });

    it("con versión nueva: versión, fecha de publicación y Actualizar a", async () => {
      const date = "2026-12-01T10:00:00Z";
      const s = await about({ status: "available", version: "2.0.12", date, dismissed: false });
      expect(within(s).getByText(`Versión 2.0.12 disponible · publicada el ${fmt.date(Date.parse(date))}`)).toBeTruthy();
      fireEvent.click(within(s).getByRole("button", { name: "Actualizar a 2.0.12" }));
      expect(updater.install).toHaveBeenCalledTimes(1);
    });

    it("la fecha sigue el idioma activo", async () => {
      await loadLanguage("en");
      setLang("en");
      updater.state = { status: "available", version: "2.0.12", date: "2026-12-01T10:00:00Z", dismissed: false };
      backend({ "plugin:app|version": () => "2.0.9" });
      renderScreen(Settings, { section: "acerca", settings: { ...saved, language: "en" } });
      const s = screen.getByRole("heading", { level: 2, name: "About" }).closest("section")!;
      expect(await within(s).findByText(/^Version 2\.0\.12 available · released on .*Dec/)).toBeTruthy();
      expect(within(s).getByRole("button", { name: "Update to 2.0.12" })).toBeTruthy();
      setLang("es");
    });

    it.each([
      ["sin fecha", undefined],
      ["con fecha inválida", "no es una fecha"],
    ])("con versión nueva %s: sin la parte de la fecha", async (_, date) => {
      const s = await about({ status: "available", version: "2.0.12", date, dismissed: false });
      expect(within(s).getByText("Versión 2.0.12 disponible")).toBeTruthy();
      expect(within(s).getByRole("button", { name: "Actualizar a 2.0.12" })).toBeTruthy();
    });

    it("tras pulsar Más tarde sigue ofreciendo la actualización", async () => {
      const s = await about({ status: "available", version: "2.0.12", dismissed: true });
      expect(within(s).getByText("Versión 2.0.12 disponible")).toBeTruthy();
      expect(within(s).queryByText("Tienes la última versión")).toBeNull();
      fireEvent.click(within(s).getByRole("button", { name: "Actualizar a 2.0.12" }));
      expect(updater.install).toHaveBeenCalledTimes(1);
    });

    it.each([
      [{ status: "downloading", version: "2.0.12", progress: null }, "Descargando…"],
      [{ status: "downloading", version: "2.0.12", progress: 1 }, "Descargando… 1%"],
      [{ status: "downloading", version: "2.0.12", progress: 100 }, "Descargando… 100%"],
      [{ status: "restarting", version: "2.0.12" }, "Reiniciando…"],
    ] as [UpdaterState, string][])("instalando %o → «%s»", async (state, text) => {
      const s = await about(state);
      expect(within(s).getByText(text)).toBeTruthy();
    });
  });
});
