import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const esc = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const rule = (selector: string) => app.match(new RegExp(`(?:^|\\n)\\s*${esc(selector)}\\s*\\{([^}]*)\\}`))?.[1] ?? "";
const decl = (selector: string, prop: string) => rule(selector).match(new RegExp(`(?:^|;|\\n)\\s*${prop}:\\s*([^;]+);`))?.[1].trim();

describe("barras de desplazamiento finas, visibles solo al desplazar", () => {
  it("todas las zonas desplazables tienen una barra fina de ancho fijo (sin saltos de maquetación)", () => {
    expect(decl("*::-webkit-scrollbar", "width")).toBe("6px");
    expect(decl("*::-webkit-scrollbar", "height")).toBe("6px");
    expect(decl("*::-webkit-scrollbar", "background")).toBe("transparent");
  });

  it("sin flechas y con el carril y la esquina transparentes", () => {
    expect(decl("*::-webkit-scrollbar-button", "display")).toBe("none");
    expect(decl("*::-webkit-scrollbar-track", "background")).toBe("transparent");
    expect(decl("*::-webkit-scrollbar-corner", "background")).toBe("transparent");
  });

  it("en reposo el pulgar es una línea redondeada e invisible, más fina que el carril", () => {
    const thumb = "*::-webkit-scrollbar-thumb";
    expect(decl(thumb, "background-color")).toBe("transparent");
    expect(decl(thumb, "border")).toBe("1.5px solid transparent");
    expect(decl(thumb, "background-clip")).toBe("padding-box");
    expect(decl(thumb, "border-radius")).toBe("var(--radius-pill)");
  });

  it("solo el elemento que se está desplazando pinta el pulgar con el acento del tema", () => {
    expect(decl("[data-scrolling]::-webkit-scrollbar-thumb", "background-color")).toBe("var(--accent-line)");
    expect(app).not.toMatch(/::-webkit-scrollbar-thumb:hover/);
  });

  it("los motores sin pseudo-elementos webkit usan las propiedades estándar con los mismos colores", () => {
    const block = app.match(/@supports not selector\(::-webkit-scrollbar\)\s*\{([\s\S]*?)\n\}/)?.[1] ?? "";
    expect(block).toMatch(/\*\s*\{[^}]*scrollbar-width:\s*thin;[^}]*scrollbar-color:\s*transparent transparent;/);
    expect(block).toMatch(/\[data-scrolling\]\s*\{[^}]*scrollbar-color:\s*var\(--accent-line\) transparent;/);
  });

  it("las propiedades estándar no se aplican fuera del @supports (en Chromium anularían las webkit)", () => {
    const outside = app.replace(/@supports not selector\(::-webkit-scrollbar\)\s*\{[\s\S]*?\n\}/, "");
    expect(outside).not.toMatch(/scrollbar-(width|color)\s*:/);
  });
});
