// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { Projects } from "../Projects";
import { backend, renderScreen, resetAll } from "../../__tests__/harness";
import type { ProjectSummary } from "../../../lib/api";

beforeEach(() => resetAll());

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

describe("Proyectos", () => {
  it("orden por coste descendente, ruta bajo el nombre y fila de totales", async () => {
    setup();
    renderScreen(Projects);
    const table = await screen.findByRole("table");
    const names = within(table).getAllByRole("rowheader").map((c) => c.textContent);
    expect(names[0]).toContain("web-shop");
    expect(names[0]).toContain("/w/web");
    expect(names[2]).toContain("(sin proyecto)");
    const foot = table.querySelector("tfoot")!.textContent!;
    expect(foot).toContain("$43.00");
    expect(foot).toContain("12");
  });

  it("columnas del diseño", async () => {
    setup();
    renderScreen(Projects);
    const heads = (await screen.findAllByRole("columnheader")).map((h) => h.textContent!.replace(/[↕↑↓]/g, "").trim());
    expect(heads).toEqual(["Proyecto", "Agentes", "Ramas", "Modelo principal", "Sesiones", "Tiempo activo", "Turnos", "Compact.", "Herramientas · errores", "Subagentes", "Coste", "Último uso"]);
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
