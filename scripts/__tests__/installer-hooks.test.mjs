import { describe, expect, it } from "vitest";
import { existsSync, readFileSync } from "node:fs";

const url = (path) => new URL(`../../src-tauri/${path}`, import.meta.url);
const read = (path) => readFileSync(url(path), "utf8");
const conf = JSON.parse(read("tauri.conf.json"));
const hooksPath = conf.bundle?.windows?.nsis?.installerHooks;
const EXE = "$INSTDIR\\agentboard-mcp.exe";

const macro = (name) => {
  const body = read(hooksPath).match(new RegExp(`!macro ${name}\\b([\\s\\S]*?)!macroend`));
  return body ? body[1] : "";
};

// Hasta la 2.x el instalador NSIS copiaba agentboard-mcp.exe junto a la app. Ya no se instala,
// pero actualizar encima no borra los archivos que dejan de venir, y el que queda puede seguir
// en marcha (registrado en algún agente): se borra en cuanto se pueda, o al reiniciar.
describe("instalador de Windows sin el servidor MCP", () => {
  it("declara un fichero de hooks NSIS que existe", () => {
    expect(hooksPath).toEqual(expect.any(String));
    expect(existsSync(url(hooksPath))).toBe(true);
  });

  it("al instalar borra el MCP que dejó una versión anterior, y sus .old", () => {
    const preinstall = macro("NSIS_HOOK_PREINSTALL");
    expect(preinstall).toContain(`Delete /REBOOTOK "${EXE}"`);
    expect(preinstall).toContain(`Delete /REBOOTOK "${EXE}*.old"`);
  });

  it("ya no aparta el MCP para sustituirlo", () => {
    expect(read(hooksPath)).not.toContain("Rename");
  });

  it("al desinstalar no deja atrás el MCP de una versión anterior", () => {
    const uninstall = macro("NSIS_HOOK_PREUNINSTALL");
    expect(uninstall).toContain(`Delete /REBOOTOK "${EXE}"`);
    expect(uninstall).toContain(`Delete /REBOOTOK "${EXE}*.old"`);
  });
});
