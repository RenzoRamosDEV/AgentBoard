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
    for (const s of ["Hola", "8", "1.2K", "1,234", "4 días", "21 días", "Sincronizado hace 5 min"]) expect(p.textContent).toContain(s);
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

  it("calendario de 26 semanas y popover «Año» que se cierra con Escape", async () => {
    mount(() => profile);
    const grid = await screen.findByRole("grid");
    expect(grid.querySelectorAll("[role=gridcell]").length).toBe(26 * 7);
    fireEvent.click(screen.getByRole("button", { name: "Año" }));
    const dialog = screen.getByRole("dialog", { name: "Contribuciones del último año" });
    expect(within(dialog).getByRole("grid").querySelectorAll("[role=gridcell]").length).toBe(53 * 7);
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Año" }));
    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "6 meses" }));
    expect(screen.queryByRole("dialog")).toBeNull();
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

  it("cabecera de pantalla «GitHub» que nombra el panel, sin título de tarjeta duplicado", async () => {
    mount(() => profile);
    await screen.findByText("The Octocat");
    const p = panel();
    const heading = within(p).getByRole("heading", { level: 2, name: "GitHub" });
    expect(p.getAttribute("aria-labelledby")).toBe(heading.id);
    expect(heading.closest(".screen-titles")).not.toBeNull();
    const sub = heading.nextElementSibling!;
    expect(sub.className).toBe("screen-question");
    expect(sub.textContent).toBe("Tu actividad en GitHub");
    const card = p.querySelector(".card")!;
    expect(heading.compareDocumentPosition(card) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(card.querySelector(".card-title")).toBeNull();
    expect(within(p).getAllByRole("heading", { name: "GitHub" })).toHaveLength(1);
  });

  it.each([
    ["en", "Your GitHub activity"],
    ["pt", "Sua atividade no GitHub"],
    ["fr", "Votre activité sur GitHub"],
  ] as const)("subtítulo traducido (%s)", async (lang, text) => {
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
