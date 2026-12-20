import { describe, expect, it } from "vitest";
import { existsSync, readFileSync } from "node:fs";

const url = (path) => new URL(`../../${path}`, import.meta.url);
const read = (path) => readFileSync(url(path), "utf8");

// El servidor MCP suelto (agentboard-mcp) ya no existe: ni crate, ni sidecar, ni artefactos.
// La pantalla «Servidores MCP» (qué servidores MCP usan tus agentes) es otra cosa y sigue.
describe("sin servidor agentboard-mcp", () => {
  it("el workspace de Cargo no tiene el crate mcp", () => {
    expect(read("src-tauri/Cargo.toml")).not.toMatch(/members\s*=\s*\[[^\]]*"mcp"/);
    expect(existsSync(url("src-tauri/mcp"))).toBe(false);
  });

  it("los instaladores no llevan el sidecar", () => {
    const conf = JSON.parse(read("src-tauri/tauri.conf.json"));
    expect(conf.bundle).not.toHaveProperty("externalBin");
    expect(existsSync(url("src-tauri/tauri.mcp.conf.json"))).toBe(false);
    expect(existsSync(url("scripts/build-mcp-sidecar.sh"))).toBe(false);
  });

  it.each([".github/workflows/release.yml", ".github/workflows/ci.yml", "scripts/set-version.sh"])(
    "%s no compila ni publica el servidor MCP",
    (path) => {
      const text = read(path);
      expect(text).not.toMatch(/agentboard-mcp|AgentBoard-MCP|tauri\.mcp\.conf|build-mcp-sidecar|src-tauri\/mcp/);
    },
  );

  it.each(["README.md", "CONTRIBUTING.md", "docs/wiki/Home.md"])("%s no documenta el servidor MCP", (path) => {
    expect(read(path)).not.toMatch(/agentboard-mcp|AgentBoard-MCP|Servidor-MCP/);
  });

  it("la guía del servidor MCP no está en la wiki", () => {
    expect(existsSync(url("docs/wiki/Servidor-MCP.md"))).toBe(false);
  });
});
