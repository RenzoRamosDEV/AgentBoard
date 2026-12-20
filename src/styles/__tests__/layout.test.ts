import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const rule = (selector: string) => app.match(new RegExp(`(?:^|\\n)${selector.replace(".", "\\.")}\\s*\\{([^}]*)\\}`))![1];
const decl = (selector: string, prop: string) => rule(selector).match(new RegExp(`(?:^|;|\\n)\\s*${prop}:\\s*([^;]+);`))?.[1].trim();

describe("columna de contenido centrada en pantallas anchas", () => {
  it("el ancho de la columna es una sola variable en el contenedor común", () => {
    expect(decl(".main-col", "--content-max")).toBe("1680px");
  });

  it("el contenido se limita a esa columna y se centra", () => {
    expect(decl(".content", "max-width")).toBe("var(--content-max)");
    expect(decl(".content", "margin-inline")).toBe("auto");
  });

  it("la barra superior alinea sus controles con la columna sin cambiar por debajo del máximo", () => {
    expect(decl(".topbar", "padding-inline")).toBe("max(24px, calc((100% - var(--content-max)) / 2 + 24px))");
  });

  it("el panel de GitHub del Resumen es una rejilla de tres secciones que se apila según su propio ancho, sin columna lateral", () => {
    expect(decl(".gh-panel", "container-type")).toBe("inline-size");
    expect(decl(".gh-body", "display")).toBe("grid");
    expect(app).toMatch(/@container \(max-width: \d+px\)\s*\{[^}]*\.gh-body\s*\{/);
    expect(app).not.toMatch(/\.overview-layout\b|\.gh-row\b/);
  });

  it("el calendario anual de GitHub usa el ancho de su columna con celdas de 10 a 14 px y, si no cabe, se desplaza", () => {
    expect(decl(".gh-cal .calendar", "max-width")).toBe("calc(14px + var(--weeks) * 16px)");
    expect(decl(".gh-cal .cal-inner", "min-width")).toBe("calc(14px + var(--weeks) * 12px)");
  });

  it("las áreas de texto solo crecen en vertical y nunca más anchas que su tarjeta", () => {
    expect(decl("textarea.input", "resize")).toBe("vertical");
    expect(decl("textarea.input", "max-width")).toBe("100%");
  });

  it("la búsqueda empuja la búsqueda y el estado al borde derecho de la barra", () => {
    expect(decl(".search-btn", "margin-left")).toBe("auto");
  });
});
