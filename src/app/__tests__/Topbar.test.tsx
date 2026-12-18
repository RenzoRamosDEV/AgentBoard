// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { TopbarView } from "../Topbar";
import { setLang } from "../../lib/i18n";
import type { AgentRow, ProjectRow } from "../../lib/api";

setLang("es");

const agent = (id: string, name: string): AgentRow => ({ id, name, logRoot: "", costUsd: 1, calls: 1 });
const project = (id: number, name: string): ProjectRow => ({ id, name, cwd: "", costUsd: 1, calls: 1 });
const agents = [agent("claude-code", "Claude Code"), agent("codex", "Codex"), agent("opencode", "OpenCode"), agent("cursor", "Cursor"), agent("gemini", "Gemini CLI")];
const projects = [project(1, "agentboard"), project(2, "web-shop"), project(3, "infra")];

function props(over: Partial<Parameters<typeof TopbarView>[0]> = {}) {
  return {
    period: { kind: "30d" } as const,
    onPeriod: vi.fn(),
    agents,
    hiddenAgents: new Set<string>(),
    onToggleAgent: vi.fn(),
    onAllAgents: vi.fn(),
    projects,
    hiddenProjects: new Set<number>(),
    onToggleProject: vi.fn(),
    onAllProjects: vi.fn(),
    pending: false,
    lastUpdate: null,
    onSearch: vi.fn(),
    ...over,
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026, 11, 12, 10, 0, 0));
});
afterEach(() => vi.useRealTimers());

describe("selector de periodo", () => {
  it("etiquetas cortas con el nombre completo y el seleccionado marcado", () => {
    render(<TopbarView {...props()} />);
    const group = screen.getByRole("radiogroup", { name: "Periodo" });
    const radios = within(group).getAllByRole("radio");
    expect(radios.map((r) => r.textContent)).toEqual(["Hoy", "7 d", "30 d", "60 d", "90 d", "Todo"]);
    expect(radios[1].getAttribute("title")).toBe("7 días");
    expect(radios[1].getAttribute("aria-label")).toBe("7 días");
    expect(radios[2].getAttribute("aria-checked")).toBe("true");
  });

  it("elegir un periodo", () => {
    const p = props();
    render(<TopbarView {...p} />);
    fireEvent.click(screen.getByRole("radio", { name: "7 días" }));
    expect(p.onPeriod).toHaveBeenCalledWith({ kind: "7d" });
  });

  it("rango personalizado: aplicar y deshabilitado si es inválido", () => {
    const p = props();
    render(<TopbarView {...p} />);
    fireEvent.click(screen.getByRole("button", { name: "Rango personalizado" }));
    const apply = screen.getByRole("button", { name: "Aplicar rango" }) as HTMLButtonElement;
    expect(apply.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Desde"), { target: { value: "2026-12-05" } });
    fireEvent.change(screen.getByLabelText("Hasta"), { target: { value: "2026-12-03" } });
    expect(apply.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Desde"), { target: { value: "2026-12-01" } });
    expect(apply.disabled).toBe(false);
    fireEvent.click(apply);
    expect(p.onPeriod).toHaveBeenCalledWith({ kind: "custom", from: new Date(2026, 11, 1).getTime(), to: new Date(2026, 11, 4).getTime() });
  });

  it("con rango personalizado ningún periodo corto está marcado", () => {
    render(<TopbarView {...props({ period: { kind: "custom", from: 0, to: 1 } })} />);
    expect(screen.getAllByRole("radio").some((r) => r.getAttribute("aria-checked") === "true")).toBe(false);
    expect(screen.getByRole("button", { name: "Rango personalizado" }).className).toContain("segment-on");
  });
});

describe("filtros de agentes y proyectos", () => {
  it("resumen del botón y como mucho 5 puntos", () => {
    const { rerender, container } = render(<TopbarView {...props()} />);
    expect(screen.getByRole("button", { name: /Todos los agentes/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Todos los proyectos/ })).toBeTruthy();
    expect(container.querySelectorAll(".filter-agents .dot")).toHaveLength(5);
    rerender(<TopbarView {...props({ hiddenAgents: new Set(["codex"]), hiddenProjects: new Set([2]) })} />);
    expect(screen.getByRole("button", { name: /4 agentes/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: /2 proyectos/ })).toBeTruthy();
  });

  it.each([
    [0, "0 agentes", "0 proyectos"],
    [1, "1 agente", "1 proyecto"],
    [2, "2 agentes", "2 proyectos"],
  ])("con %i visibles el resumen usa singular o plural", (visible, agentsText, projectsText) => {
    const hiddenAgents = new Set(agents.slice(visible).map((a) => a.id));
    const hiddenProjects = new Set(projects.slice(visible).map((x) => x.id));
    const { container } = render(<TopbarView {...props({ hiddenAgents, hiddenProjects })} />);
    expect(container.querySelector(".filter-agents button")?.textContent).toBe(agentsText);
    expect(container.querySelector(".filter-projects button")?.textContent).toBe(projectsText);
  });

  it("con nada oculto el resumen dice «Todos los …»", () => {
    const { container } = render(<TopbarView {...props()} />);
    expect(container.querySelector(".filter-agents button")?.textContent).toBe("Todos los agentes");
    expect(container.querySelector(".filter-projects button")?.textContent).toBe("Todos los proyectos");
  });

  it("menú con casillas y «Seleccionar todos»", () => {
    const p = props({ hiddenAgents: new Set(["codex"]) });
    render(<TopbarView {...p} />);
    fireEvent.click(screen.getByRole("button", { name: /4 agentes/ }));
    const codex = screen.getByRole("checkbox", { name: "Codex" }) as HTMLInputElement;
    expect(codex.checked).toBe(false);
    fireEvent.click(screen.getByRole("checkbox", { name: "Claude Code" }));
    expect(p.onToggleAgent).toHaveBeenCalledWith("claude-code");
    fireEvent.click(screen.getByRole("button", { name: "Seleccionar todos" }));
    expect(p.onAllAgents).toHaveBeenCalled();
  });

  it("los proyectos se pueden buscar", () => {
    const p = props();
    render(<TopbarView {...p} />);
    fireEvent.click(screen.getByRole("button", { name: /Todos los proyectos/ }));
    fireEvent.change(screen.getByRole("searchbox", { name: "Buscar proyecto" }), { target: { value: "WEB" } });
    expect(screen.getAllByRole("checkbox").map((c) => c.getAttribute("aria-label"))).toEqual(["web-shop"]);
    fireEvent.click(screen.getByRole("checkbox", { name: "web-shop" }));
    expect(p.onToggleProject).toHaveBeenCalledWith(2);
  });

  it("Escape cierra el menú", () => {
    render(<TopbarView {...props()} />);
    fireEvent.click(screen.getByRole("button", { name: /Todos los agentes/ }));
    fireEvent.keyDown(screen.getByRole("checkbox", { name: "Codex" }), { key: "Escape" });
    expect(screen.queryByRole("checkbox")).toBeNull();
  });
});

describe("buscar y estado", () => {
  it("botón Buscar", () => {
    const p = props();
    render(<TopbarView {...p} />);
    fireEvent.click(screen.getByRole("button", { name: /Buscar…/ }));
    expect(p.onSearch).toHaveBeenCalled();
  });

  it("sin botón de Ajustes: se llega desde la barra lateral", () => {
    render(<TopbarView {...props()} />);
    expect(screen.queryByRole("button", { name: /Ajustes/ })).toBeNull();
  });

  it("«Actualizado hace…» en reposo y «Actualizando…» con peticiones en curso", () => {
    const { rerender, container } = render(<TopbarView {...props({ lastUpdate: Date.now() - 12_000 })} />);
    expect(screen.getByText("Actualizado hace 12 s")).toBeTruthy();
    expect(container.querySelector(".status .pulse")).toBeNull();
    rerender(<TopbarView {...props({ lastUpdate: Date.now() - 12_000, pending: true })} />);
    expect(screen.getByText("Actualizando…")).toBeTruthy();
    expect(container.querySelector(".status .dot-accent.pulse")).toBeTruthy();
  });
});
