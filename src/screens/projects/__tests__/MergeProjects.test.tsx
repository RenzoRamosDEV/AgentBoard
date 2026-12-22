// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { Projects } from "../Projects";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import type { ProjectMerge, ProjectSummary } from "../../../lib/api";

beforeEach(() => resetAll());
afterEach(() => vi.restoreAllMocks());

const p = (key: string, name: string, costUsd: number, sessions: number): ProjectSummary => ({
  key,
  projectId: 1,
  name,
  path: key || null,
  agents: [],
  branches: [],
  model: null,
  sessions,
  activeMs: 0,
  turns: 0,
  compactions: 0,
  toolCalls: 0,
  toolErrors: 0,
  subagentCalls: 0,
  costUsd,
  calls: 1,
  cacheHit: 0,
  hasPrice: true,
  firstTs: 0,
  lastTs: 0,
});

const PROJECTS = [p("/w/app", "app", 10, 4), p("/w/app-feat", "app-feat", 2.5, 3), p("/o/app-fix", "app-fix", 1.25, 2), p("", "", 9, 9)];

/** Backend falso con estado: las fusiones se guardan y se listan como en el real. */
function fake({ merges = [] as ProjectMerge[], fail = "" } = {}) {
  let saved = [...merges];
  const nameOf = (key: string) => PROJECTS.find((r) => r.key === key)?.name ?? key;
  const calls = backend({
    list_project_summaries: () => PROJECTS.filter((r) => !saved.some((m) => m.from === r.key)),
    list_project_merges: () => saved,
    merge_projects: ({ into, from }) => {
      if (fail) throw fail;
      saved = [...saved, ...(from as string[]).map((f) => ({ from: f, fromName: nameOf(f), into: into as string, intoName: nameOf(into as string) }))];
      return saved;
    },
    separate_project: ({ from }) => {
      if (fail) throw fail;
      saved = saved.filter((m) => m.from !== from);
      return saved;
    },
  });
  return { calls, merges: () => saved };
}

const openMerge = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Fusionar proyectos" }));
  return screen.getByRole("dialog", { name: "Fusionar proyectos" });
};

const radios = (dialog: HTMLElement) => within(dialog).getAllByRole("radio").map((r) => r.getAttribute("aria-label"));
const boxes = (dialog: HTMLElement) => within(dialog).queryAllByRole("checkbox").map((r) => r.getAttribute("aria-label"));

describe("Fusionar proyectos", () => {
  it("el principal se elige entre los proyectos, sin «(sin proyecto)»", async () => {
    fake();
    renderScreen(Projects);
    const dialog = await openMerge();
    expect(radios(dialog)).toEqual(["app", "app-feat", "app-fix"]);
    expect(within(dialog).getByText("/o/app-fix")).toBeTruthy();
  });

  it("los demás excluyen al principal elegido y se vacían de él al cambiarlo", async () => {
    fake();
    renderScreen(Projects);
    const dialog = await openMerge();
    expect(boxes(dialog)).toEqual([]);
    fireEvent.click(within(dialog).getByRole("radio", { name: "app" }));
    expect(boxes(dialog)).toEqual(["app-feat", "app-fix"]);
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "app-feat" }));
    fireEvent.click(within(dialog).getByRole("radio", { name: "app-feat" }));
    expect(boxes(dialog)).toEqual(["app", "app-fix"]);
    expect((within(dialog).getAllByRole("checkbox") as HTMLInputElement[]).some((b) => b.checked)).toBe(false);
  });

  it("la búsqueda filtra por nombre o ruta", async () => {
    fake();
    renderScreen(Projects);
    const dialog = await openMerge();
    fireEvent.change(within(dialog).getByRole("searchbox", { name: "Buscar proyecto principal" }), { target: { value: "/O/" } });
    expect(radios(dialog)).toEqual(["app-fix"]);
  });

  it("vista previa con las sesiones y el coste que se suman y botón activo solo con principal y otro", async () => {
    fake();
    renderScreen(Projects);
    const dialog = await openMerge();
    const next = within(dialog).getByRole("button", { name: "Continuar" }) as HTMLButtonElement;
    expect(next.disabled).toBe(true);
    fireEvent.click(within(dialog).getByRole("radio", { name: "app" }));
    expect(next.disabled).toBe(true);
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "app-feat" }));
    expect(within(dialog).getByText("Se sumarán 3 sesiones y $2.50 a «app».")).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "app-fix" }));
    expect(within(dialog).getByText("Se sumarán 5 sesiones y $3.75 a «app».")).toBeTruthy();
    expect(next.disabled).toBe(false);
  });

  it("confirmar llama al comando, cierra el diálogo, lista la fusión y recarga los datos", async () => {
    const { calls } = fake();
    renderScreen(Projects);
    const dialog = await openMerge();
    fireEvent.click(within(dialog).getByRole("radio", { name: "app" }));
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "app-feat" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Continuar" }));
    expect(within(dialog).getByText(/«app-feat» pasará a contar como parte de «app»/)).toBeTruthy();
    expect(calls.some((c) => c.cmd === "merge_projects")).toBe(false);
    const before = calls.filter((c) => c.cmd === "list_project_summaries").length;
    fireEvent.click(within(dialog).getByRole("button", { name: "Fusionar" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(calls.find((c) => c.cmd === "merge_projects")!.args).toEqual({ into: "/w/app", from: ["/w/app-feat"] });
    const merged = await screen.findByRole("list", { name: "Proyectos fusionados" });
    expect(within(merged).getByText("app-feat")).toBeTruthy();
    await waitFor(() => expect(calls.filter((c) => c.cmd === "list_project_summaries").length).toBeGreaterThan(before));
  });

  it("volver desde la confirmación no fusiona nada", async () => {
    const { calls } = fake();
    renderScreen(Projects);
    const dialog = await openMerge();
    fireEvent.click(within(dialog).getByRole("radio", { name: "app" }));
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "app-fix" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Continuar" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Volver" }));
    expect((within(dialog).getByRole("checkbox", { name: "app-fix" }) as HTMLInputElement).checked).toBe(true);
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(calls.some((c) => c.cmd === "merge_projects")).toBe(false);
  });

  it("un error al fusionar se muestra y el diálogo sigue abierto", async () => {
    fake({ fail: "proyecto desconocido: /w/app" });
    renderScreen(Projects);
    const dialog = await openMerge();
    fireEvent.click(within(dialog).getByRole("radio", { name: "app" }));
    fireEvent.click(within(dialog).getByRole("checkbox", { name: "app-feat" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Continuar" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Fusionar" }));
    expect((await within(dialog).findByRole("alert")).textContent).toBe("No se pudo fusionar: proyecto desconocido: /w/app");
    expect(screen.getByRole("dialog")).toBe(dialog);
  });

  it("sin fusiones no hay lista; con ellas, cada una con su principal y «Separar»", async () => {
    fake();
    const first = renderScreen(Projects);
    await screen.findByRole("table");
    expect(screen.queryByRole("list", { name: "Proyectos fusionados" })).toBeNull();
    first.unmount();
    resetAll();
    fake({ merges: [{ from: "/o/app-fix", fromName: "app-fix", into: "/w/app", intoName: "app" }] });
    renderScreen(Projects);
    const list = await screen.findByRole("list", { name: "Proyectos fusionados" });
    const item = within(list).getByRole("listitem");
    expect(item.textContent).toContain("app-fix");
    expect(item.textContent).toContain("app");
    expect(within(item).getByText("app-fix").getAttribute("title")).toBe("/o/app-fix");
    expect(within(item).getByRole("button", { name: "Separar app-fix" })).toBeTruthy();
  });

  it("«Separar» llama al comando, quita la fusión y recarga los datos", async () => {
    const { calls } = fake({ merges: [{ from: "/o/app-fix", fromName: "app-fix", into: "/w/app", intoName: "app" }] });
    renderScreen(Projects);
    const before = (await screen.findAllByRole("rowheader")).length;
    fireEvent.click(await screen.findByRole("button", { name: "Separar app-fix" }));
    await waitFor(() => expect(screen.queryByRole("list", { name: "Proyectos fusionados" })).toBeNull());
    expect(calls.find((c) => c.cmd === "separate_project")!.args).toEqual({ from: "/o/app-fix" });
    await waitFor(() => expect(screen.getAllByRole("rowheader").length).toBe(before + 1));
  });

  it("un error al separar se muestra junto a la lista", async () => {
    fake({ merges: [{ from: "/o/app-fix", fromName: "app-fix", into: "/w/app", intoName: "app" }], fail: "boom" });
    renderScreen(Projects);
    fireEvent.click(await screen.findByRole("button", { name: "Separar app-fix" }));
    expect((await screen.findByRole("alert")).textContent).toBe("No se pudo separar: boom");
    expect(screen.getByRole("list", { name: "Proyectos fusionados" })).toBeTruthy();
  });
});
