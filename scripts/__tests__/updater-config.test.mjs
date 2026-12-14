import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

const json = (path) => JSON.parse(readFileSync(new URL(`../../src-tauri/${path}`, import.meta.url), "utf8"));
const conf = json("tauri.conf.json");

// Clave pública del updater (la privada nunca entra en el repo). Cambiarla deja sin
// actualizaciones a todas las instalaciones existentes.
const PUBKEY =
  "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDUxNjVCQzlDRUFGNTFDOTAKUldTUUhQWHFuTHhsVVFvNlVXazU2bGZ0MjRPNndxbGNLd2RDRDdRK1VZdGI4K2ExVStwRzVKdlkK";

describe("configuración del updater", () => {
  it("genera los artefactos firmados del updater", () => {
    expect(conf.bundle.createUpdaterArtifacts).toBe(true);
  });

  it("verifica con la clave pública del proyecto", () => {
    expect(conf.plugins.updater.pubkey).toBe(PUBKEY);
  });

  it("lee el latest.json de la última release publicada", () => {
    expect(conf.plugins.updater.endpoints).toEqual([
      "https://github.com/RenzoRamosDEV/AgentBoard/releases/latest/download/latest.json",
    ]);
  });

  it("instala en Windows sin pedir nada más que el progreso", () => {
    expect(conf.plugins.updater.windows.installMode).toBe("passive");
  });

  it("solo la ventana principal puede comprobar, instalar y reiniciar", () => {
    const main = json("capabilities/default.json");
    const panel = json("capabilities/panel.json");
    expect(main.windows).toEqual(["main"]);
    expect(main.permissions).toEqual(expect.arrayContaining([
      "updater:allow-check",
      "updater:allow-download-and-install",
      "process:allow-restart",
    ]));
    expect(panel.windows).toEqual(["panel"]);
    expect(panel.permissions).toEqual(["core:event:allow-listen", "core:event:allow-unlisten"]);
  });
});
