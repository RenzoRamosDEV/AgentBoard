// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { loadCollapsed, saveCollapsed, Sidebar } from "../Sidebar";
import { setLang } from "../../lib/i18n";
import type { UpdaterState } from "../../lib/updater";

setLang("es");

const base = {
  screen: "overview" as const,
  onNavigate: vi.fn(),
  collapsed: false,
  onToggleCollapsed: vi.fn(),
  watchedFiles: 3214,
  update: { status: "idle" } as UpdaterState,
  onInstall: vi.fn(),
  onDismiss: vi.fn(),
};

const fakeStorage = (init: Record<string, string> = {}) => {
  const m = new Map(Object.entries(init));
  return { m, getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};

describe("Sidebar", () => {
  it("grupos y entradas en orden, sin «By Project»", () => {
    render(<Sidebar {...base} />);
    const nav = screen.getByRole("navigation");
    expect(within(nav).getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual([
      "Resumen",
      "Gasto diario",
      "Por agente",
      "Por modelo",
      "Proyectos",
      "Por actividad",
      "Git",
      "Herramientas",
      "Comandos de shell",
      "Skills y subagentes",
      "Servidores MCP",
      "Tipos de agente",
      "Precios",
      "Ajustes",
    ]);
    expect(screen.getByText("Coste")).toBeTruthy();
    expect(screen.getByText("Configuración")).toBeTruthy();
    expect(within(screen.getByRole("button", { name: "Git" })).getByText("Nuevo")).toBeTruthy();
  });

  it("la entrada activa y la navegación", () => {
    const onNavigate = vi.fn();
    render(<Sidebar {...base} screen="git" onNavigate={onNavigate} />);
    const git = screen.getByRole("button", { name: "Git" });
    expect(git.getAttribute("aria-current")).toBe("page");
    expect(git.className).toContain("nav-on");
    fireEvent.click(screen.getByRole("button", { name: "Precios" }));
    expect(onNavigate).toHaveBeenCalledWith("pricing");
  });

  it("pie con archivos vigilados y botón de plegar", () => {
    const onToggle = vi.fn();
    render(<Sidebar {...base} onToggleCollapsed={onToggle} />);
    expect(screen.getByText("Local · 3,214 archivos")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Plegar la barra lateral" }));
    expect(onToggle).toHaveBeenCalled();
  });

  it("plegada: solo iconos con el nombre en el tooltip", () => {
    const { container } = render(<Sidebar {...base} collapsed />);
    expect(container.querySelector(".sidebar-collapsed")).toBeTruthy();
    expect(screen.queryByText("Gasto diario")).toBeNull();
    expect(screen.getByRole("button", { name: "Gasto diario" }).getAttribute("title")).toBe("Gasto diario");
    expect(screen.getByRole("button", { name: "Desplegar la barra lateral" })).toBeTruthy();
  });

  it("aviso de versión con actualizar y más tarde", () => {
    const onInstall = vi.fn();
    const onDismiss = vi.fn();
    render(<Sidebar {...base} update={{ status: "available", version: "2.4.0" }} onInstall={onInstall} onDismiss={onDismiss} />);
    expect(screen.getByText("Versión 2.4.0 disponible")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Actualizar y reiniciar" }));
    fireEvent.click(screen.getByRole("button", { name: "Más tarde" }));
    expect(onInstall).toHaveBeenCalled();
    expect(onDismiss).toHaveBeenCalled();
  });

  it("progreso de la instalación y después reiniciando", () => {
    const { rerender } = render(<Sidebar {...base} update={{ status: "downloading", version: "2.4.0", progress: 0.42 }} />);
    expect(screen.getByText("Descargando… 42%")).toBeTruthy();
    rerender(<Sidebar {...base} update={{ status: "downloading", version: "2.4.0", progress: 1 }} />);
    expect(screen.getByText("Reiniciando…")).toBeTruthy();
  });

  it("plegada con versión nueva: solo un punto sobre Ajustes", () => {
    render(<Sidebar {...base} collapsed update={{ status: "available", version: "2.4.0" }} />);
    expect(screen.queryByText("Versión 2.4.0 disponible")).toBeNull();
    expect(within(screen.getByRole("button", { name: /Ajustes/ })).getByTestId("update-dot")).toBeTruthy();
  });
});

describe("estado plegado recordado", () => {
  it("se guarda y se recupera", () => {
    const s = fakeStorage();
    expect(loadCollapsed(s)).toBe(false);
    saveCollapsed(true, s);
    expect(loadCollapsed(s)).toBe(true);
    saveCollapsed(false, s);
    expect(loadCollapsed(s)).toBe(false);
    expect(loadCollapsed(null)).toBe(false);
  });
});
