// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { GithubPanel } from "../GithubPanel";
import { resetAll } from "../../__tests__/harness";
import type { GithubProfile } from "../../../lib/api";
import { loadLanguage, setLang } from "../../../lib/i18n";

const NOW = new Date(2026, 11, 12, 12).getTime();
beforeEach(() => {
  resetAll();
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
});
afterEach(() => vi.useRealTimers());

const days = Array.from({ length: 371 }, (_, i) => {
  const d = new Date(2026, 11, 12 - i);
  const iso = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  return { date: iso, count: i === 9 ? 12 : i % 3 };
});
const profile: GithubProfile = { login: "octocat", name: "The Octocat", bio: "Hola", publicRepos: 8, followers: 1200, days, totalLastYear: 1234, currentStreak: 4, longestStreak: 21, approximate: false, fetchedAt: NOW - 5 * 60_000, stale: false, avatarDataUrl: null };

const ACCOUNT = { login: "octocat", emails: ["yo@x.com"] };

function mount(reply: () => unknown, account: typeof ACCOUNT | null = ACCOUNT) {
  const calls: string[] = [];
  mockIPC((cmd) => {
    calls.push(cmd);
    return cmd === "get_github_profile" ? reply() : cmd === "github_account" ? account : null;
  });
  const openSettings = vi.fn();
  render(<GithubPanel openSettings={openSettings} />);
  return { openSettings, calls };
}
const panel = () => screen.getByRole("complementary", { name: "GitHub" });

describe("Panel de GitHub", () => {
  it("identidad, estadísticas, rachas y sincronización", async () => {
    mount(() => profile);
    expect(await screen.findByText("The Octocat")).toBeTruthy();
    const p = panel();
    expect(within(p).getByText("@octocat")).toBeTruthy();
    expect(p.querySelectorAll(".identicon rect").length).toBeGreaterThan(0);
    for (const s of ["Hola", "8", "1.2K", "357", "4 días", "21 días", "Sincronizado hace 5 min"]) expect(p.textContent).toContain(s);
  });

  it("avatar de GitHub redondo con el login como texto alternativo", async () => {
    const avatarDataUrl = "data:image/png;base64,Zm9v";
    mount(() => ({ ...profile, avatarDataUrl }));
    const img = await screen.findByRole("img", { name: "octocat" });
    expect(img.getAttribute("src")).toBe(avatarDataUrl);
    expect(img.classList.contains("gh-avatar")).toBe(true);
    expect(panel().querySelector(".identicon")).toBeNull();
  });

  it("sin avatar se dibuja el identicon y ninguna imagen", async () => {
    mount(() => profile);
    await screen.findByText("The Octocat");
    expect(panel().querySelector("img")).toBeNull();
    expect(panel().querySelector(".identicon")).not.toBeNull();
  });

  it("el calendario de la tarjeta enseña el año en curso de enero a diciembre, sin botón ni diálogo «Año»", async () => {
    mount(() => profile);
    const grid = await screen.findByRole("grid");
    expect(grid.querySelectorAll("[role=gridcell]").length).toBe(53 * 7);
    expect(panel().querySelector(".gh-cal-head")!.textContent).toBe("2026");
    const months = [...panel().querySelectorAll(".cal-months span")].map((m) => m.textContent);
    expect(months[0]).toBe("ene");
    expect(months.filter((m) => m === "dic")).toHaveLength(1);
    expect(months.at(-1)).toBe("dic");
    expect(screen.queryByRole("button", { name: "Año" })).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each([
    ["en", "Jan"],
    ["pt", "jan"],
    ["fr", "janv"],
  ] as const)("título con el año y meses traducidos (%s)", async (lang, first) => {
    await loadLanguage(lang);
    setLang(lang);
    mount(() => profile);
    await screen.findByRole("grid");
    expect(panel().querySelector(".gh-cal-head")!.textContent).toBe("2026");
    expect(panel().querySelector(".cal-months span")!.textContent).toBe(first);
  });

  it("una caché con solo días del año pasado no rompe la vista: calendario vacío y 0 contribuciones", async () => {
    const lastYear = days.map((d) => ({ ...d, date: d.date.replace(/^2026/, "2025").replace(/^2025-12/, "2024-12") }));
    mount(() => ({ ...profile, days: lastYear, totalLastYear: 999, stale: true }));
    const grid = await screen.findByRole("grid");
    expect(grid.querySelectorAll("[role=gridcell]").length).toBe(53 * 7);
    expect(within(grid).queryAllByRole("gridcell", { name: /[1-9]\d* contribuci/ })).toHaveLength(0);
    const tiles = [...panel().querySelectorAll(".gh-stats > .gh-stat")];
    expect(tiles[2].querySelector(".kpi-value")!.textContent).toBe("0");
  });

  it.each([
    ["sin cuenta", null as typeof ACCOUNT | null, () => profile],
    ["null del backend con cuenta", ACCOUNT, () => null],
  ])("«Conecta GitHub» %s, con el icono en el botón", async (_, account, reply) => {
    const { openSettings } = mount(reply, account);
    const button = await screen.findByRole("button", { name: "Conectar GitHub" });
    expect(button.querySelector("svg[aria-hidden='true']")).toBeTruthy();
    fireEvent.click(button);
    expect(screen.getByText("Conecta GitHub")).toBeTruthy();
    expect(openSettings).toHaveBeenCalledWith("github");
  });

  it("sin cuenta no se pide el perfil", async () => {
    const { calls } = mount(() => profile, null);
    await screen.findByRole("button", { name: "Conectar GitHub" });
    expect(calls).not.toContain("get_github_profile");
  });

  it("unauthorized: la conexión rechazada se arregla en Ajustes", async () => {
    const { openSettings } = mount(() => {
      throw "unauthorized";
    });
    expect(await screen.findByText("GitHub ha rechazado la conexión. Vuelve a conectar tu cuenta.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Ir a Ajustes" }));
    expect(openSettings).toHaveBeenCalledWith("github");
  });

  it("caché antigua", async () => {
    mount(() => ({ ...profile, stale: true, fetchedAt: NOW - 2 * 3_600_000 }));
    expect(await screen.findByText("Sin conexión · actualizado hace 2 h")).toBeTruthy();
  });

  it("cabecera compacta: marca de GitHub y título que nombra el panel a la izquierda, sincronización a la derecha", async () => {
    mount(() => profile);
    await screen.findByText("The Octocat");
    const p = panel();
    expect(p.classList.contains("card")).toBe(true);
    const head = p.querySelector(":scope > .card-head")!;
    const heading = within(p).getByRole("heading", { level: 2, name: "GitHub" });
    expect(p.getAttribute("aria-labelledby")).toBe(heading.id);
    expect(heading.className).toBe("card-title");
    const title = head.firstElementChild!;
    expect(title.contains(heading)).toBe(true);
    expect(title.querySelector("svg[aria-hidden='true']")).not.toBeNull();
    expect(head.lastElementChild!.textContent).toBe("Sincronizado hace 5 min");
    expect(p.textContent).not.toContain("Tu actividad en GitHub");
    expect(p.querySelector(".screen-head, .card .card")).toBeNull();
    expect(within(p).getAllByRole("heading", { name: "GitHub" })).toHaveLength(1);
  });

  it("cuerpo en tres secciones: perfil, estadísticas en mosaicos y calendario con «Año»", async () => {
    mount(() => profile);
    await screen.findByText("The Octocat");
    const body = panel().querySelector(".gh-body")!;
    expect([...body.children].map((c) => c.className)).toEqual(["gh-who", "gh-stats", "gh-cal"]);
    expect(body.querySelector(".gh-who")!.textContent).toContain("@octocat");
    const tiles = [...body.querySelectorAll(".gh-stats > .gh-stat")];
    expect(tiles.map((d) => d.querySelector(".kpi-label")!.textContent)).toEqual(["Repos públicos", "Seguidores", "Contribuciones", "Racha actual", "Racha máxima"]);
    expect(tiles.map((d) => d.querySelector(".kpi-value")!.textContent)).toEqual(["8", "1.2K", "357", "4 días", "21 días"]);
    const cal = body.querySelector(".gh-cal")!;
    expect(cal.querySelector("[role=grid]")).not.toBeNull();
    expect(cal.querySelector(".gh-cal-head")!.textContent).toBe("2026");
  });

  it("mientras carga, el hueco tiene la altura del cuerpo horizontal", async () => {
    mount(() => new Promise(() => {}));
    await vi.waitFor(() => expect(panel().querySelector<HTMLElement>(".skeleton")).not.toBeNull());
    expect(panel().querySelector<HTMLElement>(".skeleton")!.style.height).toBe("180px");
  });

  it("sin perfil la cabecera no muestra sincronización", async () => {
    mount(() => profile, null);
    await screen.findByRole("button", { name: "Conectar GitHub" });
    expect(panel().querySelector(":scope > .card-head")!.textContent).toBe("GitHub");
  });

  it.each([
    ["en", "Synced 5 min ago"],
    ["pt", "Sincronizado há 5 min"],
    ["fr", "Synchronisé il y a 5 min"],
  ] as const)("sincronización traducida en la cabecera (%s)", async (lang, text) => {
    await loadLanguage(lang);
    setLang(lang);
    mount(() => profile);
    expect(await screen.findByText(text)).toBeTruthy();
  });

  it.each([
    ["offline", "Sin conexión con GitHub"],
    ["not_found", "No existe el usuario @octocat en GitHub"],
    ["unauthorized", "GitHub ha rechazado la conexión. Vuelve a conectar tu cuenta."],
    ["rate_limited", "GitHub ha limitado las peticiones. Vuelve a intentarlo más tarde."],
  ])("error %s", async (code, text) => {
    mount(() => {
      throw code;
    });
    expect(await screen.findByText(text)).toBeTruthy();
    expect(!!screen.queryByRole("button", { name: "Reintentar" })).toBe(code === "offline");
    expect(!!screen.queryByRole("button", { name: "Ir a Ajustes" })).toBe(code === "unauthorized");
  });
});
