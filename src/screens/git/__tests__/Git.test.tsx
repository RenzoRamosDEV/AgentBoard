// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Git } from "../Git";
import { backend, renderScreen, resetAll, SETTINGS } from "../../__tests__/harness";
import { createMockHandler } from "../../../dev/mock";
import { filterStore } from "../../../lib/filterStore";
import { queryStore } from "../../../lib/query";
import { loadLanguage, setLang } from "../../../lib/i18n";
import type { GitOverview, PullRequestList, PullRequestRow } from "../../../lib/api";
import { fmt } from "../../../lib/format";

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
  daily: [],
  skipped: [],
};
const full = (): GitOverview => ({
  ...(createMockHandler()("get_git_overview", {}) as GitOverview),
  costPerCommitUsd: null,
  skipped: [{ project: "roto", reason: "no es un repo" }],
});

describe("Git sin cuenta de GitHub", () => {
  const EXPLAIN = "La sección Git cuenta los commits hechos con los emails de tu cuenta de GitHub. Conéctala en Ajustes.";

  it("sin cuenta conectada: solo cabecera y «Conecta tu cuenta de GitHub» con el icono, sin pedir datos", async () => {
    const calls = backend({ github_account: () => null, get_git_overview: full });
    const { nav } = renderScreen(Git, { settings: WITH_USER });
    expect(screen.getByRole("heading", { level: 1 })).toBeTruthy();
    const title = await screen.findByText("Conecta tu cuenta de GitHub");
    expect(title.querySelector("svg[aria-hidden='true']")).toBeTruthy();
    expect(screen.getByText(EXPLAIN)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Ir a Ajustes" }));
    expect(nav.openSettings).toHaveBeenCalledWith("github");
    await Promise.resolve();
    expect(calls.some((c) => c.cmd === "get_git_overview")).toBe(false);
    expect(screen.queryByText(/repositorios locales/)).toBeNull();
  });

  it("si no se puede consultar la cuenta se ofrece conectarla", async () => {
    const calls = backend({
      github_account: () => {
        throw "boom";
      },
      get_git_overview: full,
    });
    renderScreen(Git, { settings: WITH_USER });
    expect(await screen.findByText("Conecta tu cuenta de GitHub")).toBeTruthy();
    expect(calls.some((c) => c.cmd === "get_git_overview")).toBe(false);
  });

  it("cuenta aún sin consultar: ni datos ni aviso de conexión", async () => {
    const calls = backend({ github_account: () => new Promise(() => {}), get_git_overview: full });
    const { container } = renderScreen(Git, { settings: WITH_USER });
    await Promise.resolve();
    expect(container.querySelector(".skeleton")).toBeTruthy();
    expect(screen.queryByText("Conecta tu cuenta de GitHub")).toBeNull();
    expect(calls.some((c) => c.cmd === "get_git_overview")).toBe(false);
  });

  it("al conectar la cuenta muestra los datos sin reiniciar", async () => {
    let account: unknown = null;
    backend({ github_account: () => account, get_git_overview: full });
    renderScreen(Git, { settings: SETTINGS });
    expect(await screen.findByText("Conecta tu cuenta de GitHub")).toBeTruthy();
    account = { login: "octocat", emails: ["yo@x.com"] };
    act(() => queryStore.invalidateAll());
    expect(await screen.findByText(/repositorios locales/)).toBeTruthy();
    expect(screen.queryByText("Conecta tu cuenta de GitHub")).toBeNull();
  });

  it("traducido al inglés", async () => {
    backend({ github_account: () => null });
    await loadLanguage("en");
    setLang("en");
    renderScreen(Git, { settings: SETTINGS });
    expect(await screen.findByText("Connect your GitHub account")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Go to Settings" })).toBeTruthy();
  });
});

describe("Git", () => {
  it("metadatos, KPIs con nulos «—» y gráfico de doble eje", async () => {
    backend({ get_git_overview: full });
    renderScreen(Git, { settings: WITH_USER });
    const kpi = (label: string) => screen.getByText(label, { selector: ".kpi-label" }).closest(".kpi")!;
    await screen.findByText("Coste medio por commit", { selector: ".kpi-label" });
    expect(kpi("Coste medio por commit").querySelector(".kpi-value")!.textContent).toBe("—");
    expect(screen.getByText(/repositorios locales/)).toBeTruthy();
    expect(screen.getByRole("img", { name: "Commits por día y gasto en IA" })).toBeTruthy();
  });

  it("al volver con datos obsoletos los muestra al instante mientras los vuelve a pedir", async () => {
    backend({ get_git_overview: full });
    const first = renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Commits del periodo", { selector: ".kpi-label" });
    first.unmount();
    let requests = 0;
    backend({
      get_git_overview: () => {
        requests++;
        return new Promise(() => {});
      },
    });
    // El resumen de git caduca al minuto; los avisos de datos de antes no lo vuelven a pedir.
    vi.setSystemTime(NOW + 60_000);
    act(() => queryStore.setGeneration(queryStore.generation() + 1));
    renderScreen(Git, { settings: WITH_USER });
    expect(screen.getByText("Commits del periodo", { selector: ".kpi-label" })).toBeTruthy();
    await vi.waitFor(() => expect(requests).toBe(1));
  });

  it("un aviso de datos antes de un minuto no vuelve a leer los repos; pasado el minuto, sí", async () => {
    let requests = 0;
    backend({
      get_git_overview: () => {
        requests++;
        return full();
      },
    });
    renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Commits del periodo", { selector: ".kpi-label" });
    expect(requests).toBe(1);
    vi.setSystemTime(NOW + 30_000);
    act(() => queryStore.setGeneration(queryStore.generation() + 1));
    await act(() => Promise.resolve());
    expect(requests).toBe(1);
    vi.setSystemTime(NOW + 60_000);
    act(() => queryStore.setGeneration(queryStore.generation() + 1));
    await vi.waitFor(() => expect(requests).toBe(2));
  });

  it("al abrir la app pinta el último resumen guardado mientras pide el actual y lo avisa", async () => {
    backend({ get_git_overview: full });
    const first = renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Commits del periodo", { selector: ".kpi-label" });
    first.unmount();
    queryStore.clear();
    expect(localStorage.getItem("agentboard.git.last")).toBeTruthy();
    let requests = 0;
    backend({
      get_git_overview: () => {
        requests++;
        return new Promise(() => {});
      },
    });
    renderScreen(Git, { settings: WITH_USER });
    expect(await screen.findByText("Commits del periodo", { selector: ".kpi-label" })).toBeTruthy();
    expect(screen.getByText("Actualizando…")).toBeTruthy();
    await vi.waitFor(() => expect(requests).toBe(1));
  });

  it("si falla la petición no se queda con el resumen guardado: ofrece reintentar", async () => {
    backend({ get_git_overview: full });
    const first = renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Commits del periodo", { selector: ".kpi-label" });
    first.unmount();
    queryStore.clear();
    backend({
      get_git_overview: () => {
        throw "boom";
      },
    });
    renderScreen(Git, { settings: WITH_USER });
    expect(await screen.findByText(/boom/)).toBeTruthy();
    expect(screen.queryByText("Actualizando…")).toBeNull();
  });

  it("un resumen guardado dañado se ignora", async () => {
    localStorage.setItem("agentboard.git.last", "{ no es json");
    backend({ get_git_overview: () => new Promise(() => {}) });
    const { container } = renderScreen(Git, { settings: WITH_USER });
    await Promise.resolve();
    expect(container.querySelector(".skeleton")).toBeTruthy();
  });

  it("ya no muestra las tablas de ramas ni de últimos commits", async () => {
    backend({ get_git_overview: full });
    renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Coste medio por commit", { selector: ".kpi-label" });
    expect(screen.queryByRole("heading", { name: "Ramas" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Últimos commits" })).toBeNull();
    expect(screen.queryByRole("columnheader", { name: "Mensaje" })).toBeNull();
  });

  it("repos omitidos con la lista en el tooltip", async () => {
    backend({ get_git_overview: full });
    renderScreen(Git, { settings: WITH_USER });
    const note = await screen.findByText("1 repositorio no se pudo leer");
    expect(note.getAttribute("title")).toBe("roto: no es un repo");
  });

  it("repos aún sin leer: «Leyendo n repositorios más…» con la lista en el tooltip, sin aviso", async () => {
    backend({ get_git_overview: () => ({ ...full(), unread: ["lento", "enorme"] }) });
    renderScreen(Git, { settings: WITH_USER });
    const note = await screen.findByText("Leyendo 2 repositorios más…");
    expect(note.getAttribute("title")).toBe("lento\nenorme");
    expect(note.className).toContain("faint");
    expect(screen.queryByText(/Resultados parciales/)).toBeNull();
  });

  it("con repos sin leer vuelve a pedir el informe hasta completarlo", async () => {
    let calls = 0;
    backend({
      get_git_overview: () => {
        calls += 1;
        return { ...full(), unread: calls === 1 ? ["enorme"] : [] };
      },
    });
    renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Leyendo 1 repositorio más…");
    await waitFor(() => expect(screen.queryByText(/Leyendo 1 repositorio más/)).toBeNull(), { timeout: 4000 });
    expect(calls).toBe(2);
    expect(screen.queryByText(/Resultados parciales/)).toBeNull();
  });

  it("si una pasada falla deja de reintentar y avisa de que los resultados son parciales", async () => {
    let calls = 0;
    backend({
      get_git_overview: () => {
        calls += 1;
        if (calls > 1) throw new Error("git colgado");
        return { ...full(), unread: ["lento", "enorme"] };
      },
    });
    renderScreen(Git, { settings: WITH_USER });
    const note = await screen.findByText("Resultados parciales: 2 repositorios sin leer por falta de tiempo", undefined, { timeout: 4000 });
    expect(note.getAttribute("title")).toBe("lento\nenorme");
    expect(note.className).toContain("warn-text");
    expect(screen.queryByText(/Leyendo/)).toBeNull();
    expect(calls).toBe(2);
  });

  describe("pasadas para completar los repos sin leer", () => {
    beforeEach(() => {
      vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"] });
      vi.setSystemTime(NOW);
    });
    const pass = () => act(() => vi.advanceTimersByTimeAsync(1500));
    const overviewCalls = (calls: { cmd: string }[]) => calls.filter((c) => c.cmd === "get_git_overview").length;

    it("tras 20 pasadas sin completar deja de pedir y avisa de resultados parciales", async () => {
      const calls = backend({ get_git_overview: () => ({ ...full(), unread: ["enorme"] }) });
      renderScreen(Git, { settings: WITH_USER });
      await act(() => vi.advanceTimersByTimeAsync(0));
      for (let i = 0; i < 19; i++) await pass();
      expect(overviewCalls(calls)).toBe(20);
      expect(screen.getByText("Leyendo 1 repositorio más…")).toBeTruthy();
      await pass();
      expect(overviewCalls(calls)).toBe(21);
      expect(screen.getByText("Resultados parciales: 1 repositorio sin leer por falta de tiempo")).toBeTruthy();
      expect(screen.queryByText(/Leyendo/)).toBeNull();
      for (let i = 0; i < 3; i++) await pass();
      expect(overviewCalls(calls)).toBe(21);
    });

    it("al desmontar la pantalla no queda ninguna pasada pendiente", async () => {
      const calls = backend({ get_git_overview: () => ({ ...full(), unread: ["enorme"] }) });
      const { unmount } = renderScreen(Git, { settings: WITH_USER });
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(screen.getByText("Leyendo 1 repositorio más…")).toBeTruthy();
      unmount();
      expect(vi.getTimerCount()).toBe(0);
      for (let i = 0; i < 3; i++) await pass();
      expect(overviewCalls(calls)).toBe(1);
    });

    it("al cambiar de periodo el recuento de pasadas vuelve a empezar", async () => {
      const calls = backend({ get_git_overview: () => ({ ...full(), unread: ["enorme"] }) });
      renderScreen(Git, { settings: WITH_USER });
      await act(() => vi.advanceTimersByTimeAsync(0));
      for (let i = 0; i < 20; i++) await pass();
      expect(screen.getByText(/Resultados parciales/)).toBeTruthy();
      act(() => filterStore.setPeriod({ kind: "7d" }));
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(screen.getByText("Leyendo 1 repositorio más…")).toBeTruthy();
      const before = overviewCalls(calls);
      await pass();
      expect(overviewCalls(calls)).toBe(before + 1);
    });
  });

  it("los recuentos de repos llevan separador de miles", async () => {
    const many = (n: number) => Array.from({ length: n }, (_, i) => `r${i}`);
    backend({
      get_git_overview: () => ({ ...full(), repos: 1234, skipped: many(1000).map((project) => ({ project, reason: "x" })), unread: many(2000) }),
    });
    renderScreen(Git, { settings: WITH_USER });
    expect(await screen.findByText(/1,234 repositorios locales/)).toBeTruthy();
    expect(screen.getByText("1,000 repositorios no se pudieron leer")).toBeTruthy();
    expect(screen.getByText("Leyendo 2,000 repositorios más…")).toBeTruthy();
  });

  it("sin repos pendientes no hay aviso de resultados parciales", async () => {
    backend({ get_git_overview: () => ({ ...full(), unread: [] }) });
    renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("1 repositorio no se pudo leer");
    expect(screen.queryByText(/Resultados parciales/)).toBeNull();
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

const DAY = 86_400_000;
const pr = (over: Partial<PullRequestRow>): PullRequestRow => ({
  project: "agentboard",
  owner: "octo",
  repo: "agentboard",
  number: 12,
  title: "feat: modo oscuro",
  author: "hubot",
  createdAt: NOW - 3_600_000,
  updatedAt: NOW,
  draft: false,
  url: "https://github.com/octo/agentboard/pull/12",
  ...over,
});
const PR_LIST = (over: Partial<PullRequestList> = {}): PullRequestList => ({
  pulls: [pr({}), pr({ project: "web", repo: "web", number: 7, title: "wip: borrador", author: null, createdAt: NOW - 10 * DAY, draft: true })],
  repos: 2,
  failures: [],
  authenticated: true,
  stale: false,
  ...over,
});
/** Como el backend: filtra por fecha de creación con inicio inclusivo y fin exclusivo. */
const prsByCreation = (list: PullRequestList) => (a: Record<string, unknown>) => {
  const f = (a.filter ?? {}) as { from?: number; to?: number };
  return { ...list, pulls: list.pulls.filter((p) => (f.from === undefined || p.createdAt >= f.from) && (f.to === undefined || p.createdAt < f.to)) };
};
const prCard = async () => (await screen.findByRole("heading", { name: "Pull requests" })).closest("section")!;
const prCalls = (calls: { cmd: string; args: Record<string, unknown> }[]) => calls.filter((c) => c.cmd === "get_pull_requests");

describe("Git · Pull requests", () => {
  it("lista las PRs abiertas con título, proyecto, repo#número, autor, fecha y «Mergear»", async () => {
    backend({ get_git_overview: full, get_pull_requests: () => PR_LIST() });
    renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    expect(await card.findByText("feat: modo oscuro")).toBeTruthy();
    expect(card.getByText("agentboard · octo/agentboard#12")).toBeTruthy();
    expect(card.getByText("web · octo/web#7")).toBeTruthy();
    expect(card.getByText("hubot")).toBeTruthy();
    expect(card.getByText(fmt.commitDate(NOW - 3_600_000, NOW))).toBeTruthy();
    expect(card.getByText("Borrador").className).toContain("chip");
    expect(card.getAllByRole("button", { name: "Mergear" })).toHaveLength(2);
    const rows = card.getAllByRole("row").slice(1);
    expect(within(rows[1]).getByText("—")).toBeTruthy();
  });

  it("pide las PRs con el periodo y los proyectos del filtro global", async () => {
    const calls = backend({ get_git_overview: full, get_pull_requests: prsByCreation(PR_LIST()) });
    renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    expect(await card.findByText("wip: borrador")).toBeTruthy();
    const first = prCalls(calls)[0].args as { filter: { from?: number }; force: boolean };
    expect(first.filter.from).toBeTypeOf("number");
    expect(first.force).toBe(false);
    act(() => filterStore.setPeriod({ kind: "7d" }));
    await waitFor(() => expect(card.queryByText("wip: borrador")).toBeNull());
    expect(card.getByText("feat: modo oscuro")).toBeTruthy();
    act(() => filterStore.setPeriod({ kind: "all" }));
    expect(await card.findByText("wip: borrador")).toBeTruthy();
    expect((prCalls(calls).at(-1)!.args as { filter: { from?: number } }).filter.from).toBeUndefined();
    act(() => filterStore.onlyProject(2, [1, 2, 3, 4]));
    await waitFor(() => expect((prCalls(calls).at(-1)!.args as { filter: { projects?: number[] } }).filter.projects).toEqual([2]));
  });

  it("«Mergear» abre la PR en GitHub sin abrir el detalle", async () => {
    const calls = backend({ get_git_overview: full, get_pull_requests: () => PR_LIST() });
    const { nav } = renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    await card.findByText("feat: modo oscuro");
    fireEvent.click(card.getAllByRole("button", { name: "Mergear" })[0]);
    await waitFor(() => expect(calls).toContainEqual({ cmd: "github_open", args: { target: "pull:octo/agentboard/12" } }));
    expect(nav.openPullRequest).not.toHaveBeenCalled();
  });

  it("al pulsar una fila abre el detalle de la PR", async () => {
    backend({ get_git_overview: full, get_pull_requests: () => PR_LIST() });
    const { nav } = renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    fireEvent.click(await card.findByText("wip: borrador"));
    expect(nav.openPullRequest).toHaveBeenCalledWith({ owner: "octo", repo: "web", number: 7, title: "wip: borrador" });
  });

  it("sin PRs en el periodo lo dice", async () => {
    backend({ get_git_overview: full, get_pull_requests: () => PR_LIST({ pulls: [] }) });
    renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    expect(await card.findByText("No hay pull requests abiertas en este periodo")).toBeTruthy();
  });

  it("sin repos de GitHub en los proyectos lo explica", async () => {
    backend({ get_git_overview: full, get_pull_requests: () => PR_LIST({ pulls: [], repos: 0 }) });
    renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    expect(await card.findByText("Ningún proyecto tiene un remoto origin en GitHub")).toBeTruthy();
  });

  it("las PRs se ven aunque no haya commits en el periodo", async () => {
    backend({ get_git_overview: () => empty, get_pull_requests: () => PR_LIST() });
    renderScreen(Git, { settings: WITH_USER });
    expect(await screen.findByText("Ningún proyecto con repositorio git en este periodo")).toBeTruthy();
    expect(await within(await prCard()).findByText("feat: modo oscuro")).toBeTruthy();
  });

  it("los repos que fallan se avisan con el motivo y la pista de acceso", async () => {
    const failures = [
      { project: "privado", repo: "octo/privado", reason: "not_found" },
      { project: "otro", repo: "octo/otro", reason: "rate_limited" },
    ];
    backend({ get_git_overview: full, get_pull_requests: () => PR_LIST({ failures }) });
    const { nav } = renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    const note = await card.findByText("2 repositorios no se pudieron consultar en GitHub");
    expect(note.getAttribute("title")).toBe("octo/privado: sin acceso (privado o inexistente)\nocto/otro: límite de peticiones de GitHub alcanzado");
    expect(card.getByText("Para ver las de repos privados, la cuenta de GitHub conectada debe tener acceso a ellos.")).toBeTruthy();
    fireEvent.click(card.getByRole("button", { name: "Ir a Ajustes" }));
    expect(nav.openSettings).toHaveBeenCalledWith("github");
  });

  it("copia sin conexión: lo avisa", async () => {
    backend({ get_git_overview: full, get_pull_requests: () => PR_LIST({ stale: true }) });
    renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    expect(await card.findByText("Sin conexión con GitHub: se muestra la última copia")).toBeTruthy();
  });

  it("si falla la consulta ofrece reintentar forzando la descarga", async () => {
    let fail = true;
    const calls = backend({
      get_git_overview: full,
      get_pull_requests: () => {
        if (fail) throw "offline";
        return PR_LIST();
      },
    });
    renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    expect(await card.findByText("No se pudo conectar con GitHub")).toBeTruthy();
    fail = false;
    fireEvent.click(card.getByRole("button", { name: "Reintentar" }));
    expect(await card.findByText("feat: modo oscuro")).toBeTruthy();
    expect((prCalls(calls).at(-1)!.args as { force: boolean }).force).toBe(true);
  });

  it("sin cuenta de GitHub no se piden las PRs", async () => {
    const calls = backend({ github_account: () => null, get_pull_requests: () => PR_LIST() });
    renderScreen(Git, { settings: WITH_USER });
    await screen.findByText("Conecta tu cuenta de GitHub");
    expect(prCalls(calls)).toHaveLength(0);
  });

  it("traducido al inglés", async () => {
    backend({ get_git_overview: full, get_pull_requests: () => PR_LIST() });
    await loadLanguage("en");
    setLang("en");
    renderScreen(Git, { settings: WITH_USER });
    const card = within(await prCard());
    expect((await card.findAllByRole("button", { name: "Merge" })).length).toBe(2);
    expect(card.getByText("Draft")).toBeTruthy();
  });
});
