import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../../src-tauri/${path}`, import.meta.url), "utf8");
const conf = JSON.parse(read("tauri.conf.json"));
const lib = read("src/lib.rs");

describe("icono de la bandeja", () => {
  // Si el código construye el icono con TrayIconBuilder y además tauri.conf.json declara
  // app.trayIcon, Tauri crea otro al arrancar y se ven dos iconos idénticos en la bandeja.
  it("se crea una sola vez: en código, no también desde tauri.conf.json", () => {
    expect(lib).toContain("TrayIconBuilder");
    expect(conf.app).not.toHaveProperty("trayIcon");
  });
});
