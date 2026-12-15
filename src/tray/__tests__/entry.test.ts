import { describe, expect, it } from "vitest";
import { existsSync, readFileSync } from "node:fs";

const read = (rel: string) => readFileSync(new URL(rel, import.meta.url), "utf8");
const scripts = (html: string) => [...html.matchAll(/<script[^>]*src="([^"]+)"/g)].map((m) => m[1]);

describe("entrada propia del panel de la bandeja", () => {
  it("tray.html carga solo la entrada del panel", () => {
    expect(scripts(read("../../../tray.html"))).toEqual(["/src/tray/main.tsx"]);
  });

  it("la build genera las dos páginas", async () => {
    const { default: config } = await import("../../../vite.config");
    const resolved = typeof config === "function" ? await config({ mode: "production", command: "build" }) : config;
    const input = resolved.build?.rollupOptions?.input as Record<string, string>;
    expect(Object.values(input).map((p) => p.replace(/\\/g, "/").split("/").pop()).sort()).toEqual(["index.html", "tray.html"]);
    expect(Object.values(input).every((p) => existsSync(p))).toBe(true);
  });

  it("el panel pinta solo TrayWindow y la ventana principal ya no lo importa", () => {
    const tray = read("../main.tsx");
    expect(tray).toMatch(/<TrayWindow\b[^>]*\/>/);
    expect(tray).toMatch(/reflectVisibility\(document\)/);
    // Solo carga el idioma activo, igual que la ventana principal.
    expect(tray).toMatch(/bootLanguage\(/);
    expect(tray).not.toMatch(/app\/Root|app\/App/);
    const main = read("../../main.tsx");
    expect(main).not.toMatch(/TrayWindow|panel=1/);
  });

  it.each([["../main.tsx"], ["../../main.tsx"]])("%s pinta el tema recordado antes de esperar a los ajustes", (entry) => {
    const source = read(entry);
    const paint = source.search(/paintInitialTheme\(/);
    expect(paint).toBeGreaterThan(-1);
    expect(paint).toBeLessThan(source.search(/await bootLanguage\(/));
  });

  it("las dos ventanas comparten tipografías y estilos", () => {
    expect(read("../main.tsx")).toMatch(/import "\.\.\/styles\/base";/);
    expect(read("../../main.tsx")).toMatch(/import "\.\/styles\/base";/);
  });

  it("la ventana del panel abre tray.html", () => {
    expect(read("../../../src-tauri/src/tray.rs")).toMatch(/WebviewUrl::App\("tray\.html"\.into\(\)\)/);
  });
});
