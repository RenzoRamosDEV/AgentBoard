// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Settings } from "../Settings";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import type { Settings as S } from "../../../lib/api";
import { accentSet } from "../../../lib/accent";
import { emit } from "@tauri-apps/api/event";
import { RAINBOW, RAINBOW_CYCLE_MS, rainbowHex } from "../../../lib/rainbow";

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
      expect(saveSettings.mock.calls[0][0]).toEqual({ ...saved, accent: RAINBOW });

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

    describe("estado de la reconstrucción", () => {
      const rebuildButton = () => within(section("Datos y privacidad")).getByRole("button", { name: /^Reconstru/ });
      const confirmRebuild = async () => {
        fireEvent.click(rebuildButton());
        fireEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Reconstruir" }));
      };

      it("«Reconstruyendo…» con el botón desactivado hasta que el backend avisa de que terminó", async () => {
        const calls = backend({ rebuild_status: () => ({ state: "idle" }), rebuild_cache: () => null });
        renderScreen(Settings, { settings: saved });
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
        renderScreen(Settings, { settings: saved });
        await waitFor(() => expect(calls.some((c) => c.cmd === "rebuild_status")).toBe(true));
        await confirmRebuild();
        await act(async () => answer({ state: "idle" }));
        expect(rebuildButton().textContent).toBe("Reconstruyendo…");
      });

      it("al abrir Ajustes con una reconstrucción en curso, se ve en curso", async () => {
        backend({ rebuild_status: () => ({ state: "running" }) });
        renderScreen(Settings, { settings: saved });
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
        renderScreen(Settings, { settings: saved });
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
        renderScreen(Settings, { settings: saved });
        await confirmRebuild();
        await act(() => emit("rebuild://status", { state: "failed", error: "falló el escaneo: sin disco" }));
        expect(screen.getByRole("alert").textContent).toBe("No se pudo reconstruir la caché: falló el escaneo: sin disco");
        expect(rebuildButton().textContent).toBe("Reconstruir caché…");
      });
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
      renderScreen(Settings, { settings: saved });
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
      renderScreen(Settings, { settings: saved });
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
      renderScreen(Settings, { settings: saved });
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
      renderScreen(Settings, { settings: saved });
      fireEvent.click(await within(gh()).findByRole("button", { name: "Desconectar" }));
      expect((await within(gh()).findByRole("alert")).textContent).toContain("No se pudo acceder al almacén de credenciales del sistema");
      expect(within(gh()).getByText("@octocat")).toBeTruthy();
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
