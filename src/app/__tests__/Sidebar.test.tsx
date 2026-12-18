// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { loadCollapsed, Logo, saveCollapsed, Sidebar } from "../Sidebar";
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
    render(<Sidebar {...base} update={{ status: "available", version: "2.4.0", dismissed: false }} onInstall={onInstall} onDismiss={onDismiss} />);
    expect(screen.getByText("Versión 2.4.0 disponible")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Actualizar y reiniciar" }));
    fireEvent.click(screen.getByRole("button", { name: "Más tarde" }));
    expect(onInstall).toHaveBeenCalled();
    expect(onDismiss).toHaveBeenCalled();
  });

  it.each([
    [null, "Descargando…"],
    [0, "Descargando… 0%"],
    [1, "Descargando… 1%"],
    [42, "Descargando… 42%"],
    [100, "Descargando… 100%"],
  ])("progreso %s (porcentaje 0–100) → «%s»", (progress, text) => {
    render(<Sidebar {...base} update={{ status: "downloading", version: "2.4.0", progress }} />);
    expect(screen.getByRole("status").textContent).toBe(text);
  });

  it("reiniciando solo cuando la descarga ha terminado", () => {
    render(<Sidebar {...base} update={{ status: "restarting", version: "2.4.0" }} />);
    expect(screen.getByRole("status").textContent).toBe("Reiniciando…");
  });

  it.each([
    ["sin comprobar", { status: "idle" }],
    ["buscando", { status: "checking" }],
    ["al día", { status: "upToDate" }],
    ["error al comprobar", { status: "error" }],
    ["versión aplazada con Más tarde", { status: "available", version: "2.4.0", dismissed: true }],
  ] as [string, UpdaterState][])("%s: sin aviso ni punto", (_, update) => {
    const { rerender } = render(<Sidebar {...base} update={update} />);
    expect(screen.queryByRole("status")).toBeNull();
    rerender(<Sidebar {...base} collapsed update={update} />);
    expect(screen.queryByTestId("update-dot")).toBeNull();
  });

  it("plegada con versión nueva: solo un punto sobre Ajustes", () => {
    render(<Sidebar {...base} collapsed update={{ status: "available", version: "2.4.0", dismissed: false }} />);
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

describe("Logo", () => {
  const mark = () => {
    const box = render(<Logo />).container.querySelector(".logo-icon")!;
    return { box, svg: box.querySelector("svg")!, path: box.querySelector("svg > path")! };
  };

  it("es el gato en un viewBox de 100 y de 16 px, decorativo", () => {
    const { box, svg, path } = mark();
    expect(box.hasAttribute("aria-hidden")).toBe(true);
    expect(svg.getAttribute("viewBox")).toBe("0 0 100 100");
    expect([svg.getAttribute("width"), svg.getAttribute("height")]).toEqual(["16", "16"]);
    const d = path.getAttribute("d")!;
    expect(d.startsWith("M64.97 0C")).toBe(true);
    expect(d.endsWith("73.85 55.49Z")).toBe(true);
  });

  it("las líneas de las patas, la cola y el pecho son huecos: cinco contornos con evenodd", () => {
    const { path } = mark();
    expect(path.getAttribute("d")!.match(/M/g)).toHaveLength(5);
    expect(path.getAttribute("fill-rule")).toBe("evenodd");
  });

  it("toma el color del acento: relleno currentColor, sin color propio ni trazo", () => {
    const { box, svg, path } = mark();
    expect(path.getAttribute("fill")).toBe("currentColor");
    for (const el of [svg, path]) {
      expect(el.getAttribute("stroke")).toBeNull();
      expect(el.getAttribute("style")).toBeNull();
      expect(el.getAttribute("color")).toBeNull();
    }
    expect(svg.getAttribute("fill") ?? "currentColor").toBe("currentColor");
    expect(box.innerHTML).not.toMatch(/#[0-9a-f]{3,8}\b|rgb|hsl/i);
  });
});
