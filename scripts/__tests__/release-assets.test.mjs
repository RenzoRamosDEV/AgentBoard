import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { buildLatestJson, finalName } from "../release-assets.mjs";

const V = "2.1.0";

describe("finalName", () => {
  it.each([
    ["AgentBoard_2.1.0_amd64.AppImage", "AgentBoard-App_2.1.0_linux_x86_64.AppImage"],
    ["AgentBoard_2.1.0_amd64.deb", "AgentBoard-App_2.1.0_linux_x86_64.deb"],
    ["AgentBoard-2.1.0-1.x86_64.rpm", "AgentBoard-App_2.1.0_linux_x86_64.rpm"],
    ["AgentBoard_2.1.0_x64-setup.exe", "AgentBoard-App_2.1.0_windows_x64-setup.exe"],
    ["AgentBoard_2.1.0_x64_en-US.msi", "AgentBoard-App_2.1.0_windows_x64.msi"],
    ["AgentBoard_2.1.0_universal.dmg", "AgentBoard-App_2.1.0_macos_universal.dmg"],
    ["AgentBoard_universal.app.tar.gz", "AgentBoard-App_2.1.0_macos_universal.app.tar.gz"],
  ])("renombra el instalador %s", (name, expected) => {
    expect(finalName(name, V)).toBe(expected);
  });

  it.each([
    ["AgentBoard_2.1.0_amd64.AppImage.sig", "AgentBoard-App_2.1.0_linux_x86_64.AppImage.sig"],
    ["AgentBoard_2.1.0_x64-setup.exe.sig", "AgentBoard-App_2.1.0_windows_x64-setup.exe.sig"],
    ["AgentBoard_2.1.0_x64_en-US.msi.sig", "AgentBoard-App_2.1.0_windows_x64.msi.sig"],
    ["AgentBoard_universal.app.tar.gz.sig", "AgentBoard-App_2.1.0_macos_universal.app.tar.gz.sig"],
  ])("renombra la firma %s junto a su instalador", (name, expected) => {
    expect(finalName(name, V)).toBe(expected);
  });

  it.each([
    ["ya renombrado", "AgentBoard-App_2.1.0_linux_x86_64.AppImage"],
    ["firma ya renombrada", "AgentBoard-App_2.1.0_windows_x64.msi.sig"],
    ["MCP suelto", "AgentBoard-MCP_2.1.0_windows_x64.exe"],
    ["manifiesto", "latest.json"],
    ["exe que no es instalador", "AgentBoard_2.1.0_x64.exe"],
    ["desconocido", "notas.txt"],
    ["firma de un paquete no actualizable", "AgentBoard_2.1.0_amd64.deb.sig"],
    ["firma de un desconocido", "notas.txt.sig"],
    ["firma sin nombre", ".sig"],
  ])("no renombra: %s", (_, name) => {
    expect(finalName(name, V)).toBeNull();
  });
});

const SIGS = {
  "AgentBoard-App_2.1.0_windows_x64-setup.exe.sig": "c2lnLW5zaXM=",
  "AgentBoard-App_2.1.0_windows_x64.msi.sig": "c2lnLW1zaQ==",
  "AgentBoard-App_2.1.0_linux_x86_64.AppImage.sig": "c2lnLWFwcGltYWdl\n",
  "AgentBoard-App_2.1.0_macos_universal.app.tar.gz.sig": "c2lnLW1hYw==",
};

const INSTALLERS = [
  "AgentBoard-App_2.1.0_windows_x64-setup.exe",
  "AgentBoard-App_2.1.0_windows_x64.msi",
  "AgentBoard-App_2.1.0_linux_x86_64.AppImage",
  "AgentBoard-App_2.1.0_linux_x86_64.deb",
  "AgentBoard-App_2.1.0_linux_x86_64.rpm",
  "AgentBoard-App_2.1.0_macos_universal.dmg",
  "AgentBoard-App_2.1.0_macos_universal.app.tar.gz",
  "AgentBoard-MCP_2.1.0_linux_x86_64",
  "AgentBoard-MCP_2.1.0_windows_x64.exe",
  "AgentBoard-MCP_2.1.0_macos_universal",
];

const assets = (sigs = SIGS, installers = INSTALLERS) => [
  ...installers.map((name) => ({ name })),
  ...Object.entries(sigs).map(([name, content]) => ({ name, content })),
];

const build = (over = {}) =>
  buildLatestJson({
    version: V,
    tag: "v2.1.0",
    repo: "RenzoRamosDEV/AgentBoard",
    pubDate: "2026-12-06T10:00:00.000Z",
    notes: "Notas de la versión",
    assets: assets(),
    ...over,
  });

const without = (key) => Object.fromEntries(Object.entries(SIGS).filter(([k]) => k !== key));

describe("buildLatestJson", () => {
  it("release completa: coincide con el golden", () => {
    const golden = JSON.parse(readFileSync(new URL("../__golden__/latest-json-completa.json", import.meta.url), "utf8"));
    expect(build()).toEqual(golden);
  });

  it("la clave de versión y fecha van tal cual", () => {
    const out = build();
    expect(out.version).toBe("2.1.0");
    expect(out.pub_date).toBe("2026-12-06T10:00:00.000Z");
  });

  it("sin la .sig del msi, falta solo windows-x86_64-msi", () => {
    const out = build({ assets: assets(without("AgentBoard-App_2.1.0_windows_x64.msi.sig")) });
    expect(Object.keys(out.platforms)).toEqual([
      "windows-x86_64",
      "windows-x86_64-nsis",
      "linux-x86_64",
      "linux-x86_64-appimage",
      "darwin-aarch64",
      "darwin-x86_64",
      "darwin-aarch64-app",
      "darwin-x86_64-app",
    ]);
  });

  it("sin la .sig del NSIS, windows-x86_64 no cae al msi", () => {
    const out = build({ assets: assets(without("AgentBoard-App_2.1.0_windows_x64-setup.exe.sig")) });
    expect(out.platforms["windows-x86_64"]).toBeUndefined();
    expect(out.platforms["windows-x86_64-nsis"]).toBeUndefined();
    expect(out.platforms["windows-x86_64-msi"].url).toMatch(/\.msi$/);
  });

  it.each([
    ["vacía", ""],
    ["solo espacios", " \n"],
  ])("una .sig %s cuenta como sin firma", (_, content) => {
    const sigs = { ...SIGS, "AgentBoard-App_2.1.0_linux_x86_64.AppImage.sig": content };
    const out = build({ assets: assets(sigs) });
    expect(out.platforms["linux-x86_64"]).toBeUndefined();
    expect(out.platforms["linux-x86_64-appimage"]).toBeUndefined();
  });

  it("una .sig cuyo instalador no está en la release se ignora", () => {
    const installers = INSTALLERS.filter((n) => !n.endsWith(".app.tar.gz"));
    const out = build({ assets: assets(SIGS, installers) });
    expect(out.platforms["darwin-aarch64"]).toBeUndefined();
    expect(out.platforms["darwin-x86_64-app"]).toBeUndefined();
  });

  it("assets de otra versión no cuentan", () => {
    const old = assets().map((a) => ({ ...a, name: a.name.replace("2.1.0", "2.0.9") }));
    expect(() => build({ assets: old })).toThrow(/ninguna plataforma/);
  });

  it("assets sin el contenido de su firma (instaladores) no se toman como firmas", () => {
    const sigNames = Object.keys(SIGS).map((name) => ({ name }));
    expect(() => build({ assets: [...INSTALLERS.map((name) => ({ name })), ...sigNames] })).toThrow(/ninguna plataforma/);
  });

  it.each([
    ["sin notas", undefined],
    ["notas vacías", ""],
  ])("%s: no incluye notes", (_, notes) => {
    expect(build({ notes })).not.toHaveProperty("notes");
  });

  it("sin ningún instalador firmado lanza un error", () => {
    expect(() => build({ assets: assets({}) })).toThrow(/ninguna plataforma/);
  });

  it("la URL usa el repo y el tag recibidos", () => {
    const out = build({ repo: "otro/repo", tag: "v9.9.9" });
    expect(out.platforms["linux-x86_64"].url).toBe(
      "https://github.com/otro/repo/releases/download/v9.9.9/AgentBoard-App_2.1.0_linux_x86_64.AppImage",
    );
  });
});
