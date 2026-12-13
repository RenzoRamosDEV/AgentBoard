// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { Projects } from "../Projects";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import type { ProjectSummary } from "../../../lib/api";

beforeEach(() => resetAll());
afterEach(() => vi.restoreAllMocks());

const STORAGE_KEY = "agentboard.projects.columns";
const DEFAULT_HEADS = ["Proyecto", "Coste", "Agentes", "Sesiones", "Tiempo activo", "Modelo principal"];

const p = (key: string, name: string, costUsd: number, extra: Partial<ProjectSummary> = {}): ProjectSummary => ({
  key,
  projectId: 1,
  name,
  path: key || null,
  agents: [{ id: "claude-code", name: "Claude Code" }],
  branches: ["main", "dev"],
  model: "claude-opus-5-5",
  sessions: 4,
  activeMs: 2 * 3_600_000,
  turns: 30,
  compactions: 1,
  toolCalls: 100,
  toolErrors: 7,
  subagentCalls: 2,
  costUsd,
  calls: 50,
  cacheHit: 0.9,
  hasPrice: true,
  firstTs: 0,
  lastTs: Date.now() - 3_600_000,
  ...extra,
});

const setup = () => backend({ list_project_summaries: () => [p("/w/agentboard", "agentboard", 12), p("/w/web", "web-shop", 30), p("", "", 1)] });

const heads = async () => (await screen.findAllByRole("columnheader")).map((h) => h.textContent!.replace(/[↕↑↓]/g, "").trim());

const openColumns = async () => {
  const button = await screen.findByRole("button", { name: "Columnas" });
  fireEvent.click(button);
  return button;
};

describe("Proyectos", () => {
  it("orden por coste descendente, solo el nombre en la fila y fila de totales", async () => {
    setup();
    renderScreen(Projects);
    const table = await screen.findByRole("table");
    const names = within(table).getAllByRole("rowheader");
    expect(names.map((c) => c.textContent)).toEqual(["web-shop", "agentboard", "(sin proyecto)"]);
    expect(table.querySelector(".cell-two")).toBeNull();
    const foot = table.querySelector("tfoot")!.textContent!;
    expect(foot).toContain("$43.00");
    expect(foot).toContain("12");
  });

  it("la ruta completa va en el title del nombre; sin ruta no hay title", async () => {
    setup();
    renderScreen(Projects);
    const table = await screen.findByRole("table");
    expect(within(table).getByText("web-shop").getAttribute("title")).toBe("/w/web");
    expect(within(table).getByText("(sin proyecto)").hasAttribute("title")).toBe(false);
  });

  it("columnas esenciales por defecto y sin ancho mínimo forzado", async () => {
    setup();
    renderScreen(Projects);
    expect(await heads()).toEqual(DEFAULT_HEADS);
    expect(screen.getByRole("table").style.minWidth).toBe("");
  });

  it("el selector lista todas las columnas menos Proyecto, marcando las visibles", async () => {
    setup();
    renderScreen(Projects);
    const button = await openColumns();
    expect(button.getAttribute("aria-expanded")).toBe("true");
    const boxes = screen.getAllByRole("checkbox") as HTMLInputElement[];
    expect(boxes.map((b) => b.getAttribute("aria-label"))).toEqual([
      "Coste",
      "Agentes",
      "Sesiones",
      "Tiempo activo",
      "Modelo principal",
      "Ramas",
      "Turnos",
      "Compact.",
      "Herramientas · errores",
      "Subagentes",
      "Último uso",
    ]);
    expect(boxes.filter((b) => b.checked).map((b) => b.getAttribute("aria-label"))).toEqual(DEFAULT_HEADS.slice(1));
  });

  it("mostrar una oculta y ocultar una por defecto cambia la tabla y se guarda", async () => {
    setup();
    renderScreen(Projects);
    await openColumns();
    fireEvent.click(screen.getByRole("checkbox", { name: "Ramas" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Agentes" }));
    expect(await heads()).toEqual(["Proyecto", "Coste", "Sesiones", "Tiempo activo", "Modelo principal", "Ramas"]);
    expect(JSON.parse(localStorage.getItem(STORAGE_KEY)!)).toEqual(["name", "cost", "sessions", "active", "model", "branches"]);
  });

  it("restaura la elección guardada en el orden canónico", async () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(["turns", "name", "cost"]));
    setup();
    renderScreen(Projects);
    expect(await heads()).toEqual(["Proyecto", "Coste", "Turnos"]);
  });

  it("Proyecto siempre visible aunque no esté guardado; claves desconocidas se ignoran", async () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(["bogus", "subagents"]));
    setup();
    renderScreen(Projects);
    expect(await heads()).toEqual(["Proyecto", "Subagentes"]);
  });

  it.each([
    ["JSON corrupto", "{no json"],
    ["no es una lista", JSON.stringify({ cost: true })],
    ["texto con claves conocidas", JSON.stringify("name turns")],
    ["lista vacía", "[]"],
    ["solo claves desconocidas", JSON.stringify(["bogus", 3])],
    ["elementos no texto", JSON.stringify([1, null])],
  ])("valor guardado inválido (%s) vuelve a las columnas por defecto", async (_, raw) => {
    localStorage.setItem(STORAGE_KEY, raw);
    setup();
    renderScreen(Projects);
    expect(await heads()).toEqual(DEFAULT_HEADS);
  });

  it("si el almacenamiento falla al guardar, la tabla cambia igualmente", async () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota");
    });
    setup();
    renderScreen(Projects);
    await openColumns();
    fireEvent.click(screen.getByRole("checkbox", { name: "Turnos" }));
    expect(await heads()).toEqual([...DEFAULT_HEADS, "Turnos"]);
  });

  it("Escape cierra el selector de columnas", async () => {
    setup();
    renderScreen(Projects);
    const button = await openColumns();
    fireEvent.keyDown(screen.getByRole("checkbox", { name: "Coste" }), { key: "Escape" });
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(button.getAttribute("aria-expanded")).toBe("false");
  });

  it("búsqueda y mensaje sin coincidencias", async () => {
    setup();
    renderScreen(Projects);
    const search = await screen.findByRole("searchbox", { name: "Buscar proyecto" });
    fireEvent.change(search, { target: { value: "AGENT" } });
    expect(within(screen.getByRole("table")).getAllByRole("rowheader")).toHaveLength(1);
    fireEvent.change(search, { target: { value: "zzz" } });
    expect(screen.getByText("Ningún proyecto coincide con «zzz».")).toBeTruthy();
  });

  it("clic abre el detalle", async () => {
    setup();
    const { nav } = renderScreen(Projects);
    fireEvent.click((await screen.findByRole("rowheader", { name: /agentboard/ })).closest("tr")!);
    expect(nav.openProject).toHaveBeenCalledWith("/w/agentboard", "agentboard");
  });
});
