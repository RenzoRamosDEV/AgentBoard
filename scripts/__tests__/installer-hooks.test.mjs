import { describe, expect, it } from "vitest";
import { existsSync, readFileSync } from "node:fs";

const url = (path) => new URL(`../../src-tauri/${path}`, import.meta.url);
const read = (path) => readFileSync(url(path), "utf8");
const conf = JSON.parse(read("tauri.conf.json"));
const mcpConf = JSON.parse(read("tauri.mcp.conf.json"));
const hooksPath = conf.bundle?.windows?.nsis?.installerHooks;
const EXE = "$INSTDIR\\agentboard-mcp.exe";

const macro = (name) => {
  const body = read(hooksPath).match(new RegExp(`!macro ${name}\\b([\\s\\S]*?)!macroend`));
  return body ? body[1] : "";
};

// Claude Code mantiene agentboard-mcp.exe en marcha como servidor MCP, así que Windows lo
// tiene bloqueado: el instalador NSIS no puede sobrescribirlo y aborta la actualización a
// medias. Windows sí permite renombrar un exe en uso, así que hay que apartarlo antes de copiar.
describe("instalador de Windows con el MCP en uso", () => {
  it("declara un fichero de hooks NSIS que existe", () => {
    expect(hooksPath).toEqual(expect.any(String));
    expect(existsSync(url(hooksPath))).toBe(true);
  });

  it("la configuración del sidecar no pisa los hooks del instalador", () => {
    expect(mcpConf.bundle).not.toHaveProperty("windows");
  });

  it("antes de copiar archivos aparta el MCP renombrándolo y programa su borrado", () => {
    const preinstall = macro("NSIS_HOOK_PREINSTALL");
    expect(preinstall).toContain(`Rename "${EXE}" "${EXE}.old"`);
    expect(preinstall).toContain(`Delete /REBOOTOK "${EXE}.old"`);
  });

  // Si un MCP apartado en una actualización anterior sigue vivo, el .old no se puede borrar
  // y el Rename fallaría por existir ya el destino.
  it("aparta antes un .old que siga en uso para que el Rename no falle", () => {
    const preinstall = macro("NSIS_HOOK_PREINSTALL");
    const staleAside = preinstall.indexOf(`Rename "${EXE}.old" "${EXE}.`);
    expect(staleAside).toBeGreaterThan(-1);
    expect(staleAside).toBeLessThan(preinstall.indexOf(`Rename "${EXE}" "${EXE}.old"`));
  });

  it("al desinstalar no deja atrás el MCP aunque esté en uso", () => {
    const uninstall = macro("NSIS_HOOK_PREUNINSTALL") + macro("NSIS_HOOK_POSTUNINSTALL");
    expect(uninstall).toContain(`Delete /REBOOTOK "${EXE}"`);
  });
});
