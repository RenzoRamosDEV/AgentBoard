// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { Git } from "../Git";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import { createMockHandler } from "../../../dev/mock";
import { filterStore } from "../../../lib/filterStore";
import { setLang } from "../../../lib/i18n";
import type { GitOverview } from "../../../lib/api";

const WITH_USER = { ...SETTINGS, githubUser: "octocat" };
const NOW = new Date(2026, 11, 12, 22).getTime();
beforeEach(() => {
  resetAll();
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
});
afterEach(() => vi.useRealTimers());

const empty: GitOverview = {
  gitAvailable: true,
  repos: 0,
  commits: 0,
  commitsPerDay: 0,
  activeBranches: 0,
  mergedBranches: 0,
  abandonedBranches: 0,
  costPerCommitUsd: null,
  costPerMergedBranchUsd: null,
  daily: [],
  branches: [],
  commitsLatest: [],
  skipped: [],
};
const full = (): GitOverview => ({
  ...(createMockHandler()("get_git_overview", {}) as GitOverview),
  costPerMergedBranchUsd: null,
  commitsLatest: [
    { hash: "a1", shortHash: "a1b2c3d", subject: "feat: algo", branch: "main", projectKey: "/w", project: "agentboard", ts: NOW - 3_600_000, costUsd: 1.25 },
    { hash: "b2", shortHash: "b2c3d4e", subject: "fix: otra", branch: "dev", projectKey: "/w", project: "agentboard", ts: NOW - 26 * 3_600_000, costUsd: null },
  ],
  skipped: [{ project: "roto", reason: "no es un repo" }],
});

describe("Git sin cuenta de GitHub", () => {
  it.each([
    ["nulo", null],
    ["vacío", ""],
    ["solo espacios", "   "],
  ])("usuario %s: solo cabecera y «Conecta tu cuenta de GitHub», sin pedir datos", async (_, githubUser) => {
    const calls = backend({ get_git_overview: full });
    const { nav } = renderScreen(Git, { settings: { ...SETTINGS, githubUser } });
    expect(screen.getByRole("heading", { level: 1 })).toBeTruthy();
    expect(screen.getByText("Conecta tu cuenta de GitHub")).toBeTruthy();
    expect(screen.getByText("La sección Git necesita tu usuario de GitHub configurado en Ajustes.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Ir a Ajustes" }));
    expect(nav.openSettings).toHaveBeenCalledWith("github");
    await Promise.resolve();
    expect(calls.some((c) => c.cmd === "get_git_overview")).toBe(false);
    expect(screen.queryByText(/repositorios locales/)).toBeNull();
  });

  it("ajustes aún sin cargar: ni datos ni aviso de conexión", async () => {
    const calls = backend({ get_git_overview: full });
    const { container } = renderScreen(Git, { settings: null });
    await Promise.resolve();
    expect(container.querySelector(".skeleton")).toBeTruthy();
    expect(screen.queryByText("Conecta tu cuenta de GitHub")).toBeNull();
    expect(calls.some((c) => c.cmd === "get_git_overview")).toBe(false);
  });

  it("al configurar el usuario en Ajustes muestra los datos sin reiniciar", async () => {
    backend({ get_git_overview: full });
    const { rerender, nav, saveSettings } = renderScreen(Git, { settings: SETTINGS });
    expect(screen.getByText("Conecta tu cuenta de GitHub")).toBeTruthy();
    rerender(<Git nav={nav} saveSettings={saveSettings} settings={WITH_USER} />);
    expect(await screen.findByText(/repositorios locales/)).toBeTruthy();
    expect(screen.queryByText("Conecta tu cuenta de GitHub")).toBeNull();
  });

  it("traducido al inglés", () => {
    backend();
    setLang("en");
    renderScreen(Git, { settings: SETTINGS });
    expect(screen.getByText("Connect your GitHub account")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Go to Settings" })).toBeTruthy();
  });
});

describe("Git", () => {
  it("metadatos, KPIs con nulos «—» y gráfico de doble eje", async () => {
    backend({ get_git_overview: full });
    renderScreen(Git, { settings: WITH_USER });
    const kpi = (label: string) => screen.getByText(label, { selector: ".kpi-label" }).closest(".kpi")!;
    await screen.findByText("Coste medio por rama fusionada", { selector: ".kpi-label" });
    expect(kpi("Coste medio por rama fusionada").querySelector(".kpi-value")!.textContent).toBe("—");
    expect(screen.getByText(/repositorios locales/)).toBeTruthy();
    expect(screen.getByRole("img", { name: "Commits por día y gasto en IA" })).toBeTruthy();
  });

  it("ramas con chips de estado", async () => {
    backend({ get_git_overview: full });
    renderScreen(Git, { settings: WITH_USER });
    const card = (await screen.findByRole("heading", { name: "Ramas" })).closest("section")!;
    expect(within(card).getAllByText("Fusionada")[0].className).toContain("chip-success");
    expect(within(card).getAllByText("Activa")[0].className).toContain("chip-accent");
    expect(within(card).getAllByText("Abandonada")[0].className).toContain("chip-neutral");
  });

  it("últimos commits con fecha relativa y «sin sesiones»", async () => {
    backend({ get_git_overview: full });
    renderScreen(Git, { settings: WITH_USER });
    const card = (await screen.findByRole("heading", { name: "Últimos commits" })).closest("section")!;
    expect(within(card).getByText("hoy 21:00")).toBeTruthy();
    expect(within(card).getByText("ayer 20:00")).toBeTruthy();
    expect(within(card).getByText("sin sesiones").className).toContain("faint");
    expect(within(card).getByText("$1.25")).toBeTruthy();
  });

  it("repos omitidos con la lista en el tooltip", async () => {
    backend({ get_git_overview: full });
    renderScreen(Git, { settings: WITH_USER });
    const note = await screen.findByText("1 repositorios no se pudieron leer");
    expect(note.getAttribute("title")).toBe("roto: no es un repo");
  });

  it("vacío (el del stub) con «Ampliar a 90 días», oculto con 90 días", async () => {
    backend({ get_git_overview: () => empty });
    const { unmount } = renderScreen(Git, { settings: WITH_USER });
    expect(await screen.findByText("Ningún proyecto con repositorio git en este periodo")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Ampliar a 90 días" }));
    expect(filterStore.get().period).toEqual({ kind: "90d" });
    unmount();
    renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Ningún proyecto con repositorio git en este periodo");
    expect(screen.queryByRole("button", { name: "Ampliar a 90 días" })).toBeNull();
  });

  it("sin git instalado", async () => {
    backend({ get_git_overview: () => ({ ...empty, gitAvailable: false }) });
    renderScreen(Git, { settings: WITH_USER });
    expect(await screen.findByText("No se encontró git en este equipo")).toBeTruthy();
  });
});
