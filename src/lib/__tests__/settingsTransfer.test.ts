import { describe, expect, it } from "vitest";
import type { Settings } from "../api";
import { exportSettings, hasProjectBudgets, MAX_FILE_CHARS, parseSettings, resolvePatch } from "../settingsTransfer";

const settings: Settings = {
  language: "es", monthlyBudget: 250, dailyBudget: null,
  budgets: [
    { kind: "project", key: "/w/atlas", label: "atlas", monthly: 40 },
    { kind: "agent", key: "codex", label: "Codex", monthly: 30 },
  ],
  alertAt80: true, alertAt100: false, trayShowsToday: true, memoryOnly: true, keepHistory: true,
  accent: "#3aa0f2", theme: "oscuro", githubUser: "octocat", githubEmails: ["yo@x.com"],
};
const file = (over: Record<string, unknown> = {}, top: Record<string, unknown> = {}) =>
  JSON.stringify({ format: "agentboard-settings", version: 1, settings: { language: "en", ...over }, ...top });

describe("exportSettings", () => {
  it("solo los campos de la lista: nada de GitHub ni de la caché", () => {
    const out = exportSettings(settings);
    expect(Object.keys(out.settings).sort()).toEqual(["accent", "alertAt100", "alertAt80", "budgets", "dailyBudget", "language", "monthlyBudget", "theme", "trayShowsToday"]);
    const text = JSON.stringify(out);
    for (const secret of ["octocat", "yo@x.com", "memoryOnly", "keepHistory", "githubToken"]) expect(text).not.toContain(secret);
  });

  it("los presupuestos por proyecto, solo si se piden", () => {
    expect(exportSettings(settings).settings.budgets).toEqual([settings.budgets[1]]);
    expect(exportSettings(settings, { projectBudgets: true }).settings.budgets).toEqual(settings.budgets);
  });

  it("ida y vuelta", () => {
    const out = parseSettings(JSON.stringify(exportSettings(settings, { projectBudgets: true })));
    expect(out).toEqual({ ok: true, patch: exportSettings(settings, { projectBudgets: true }).settings });
  });
});

describe("parseSettings", () => {
  it("rechaza lo que no es JSON, no es de AgentBoard o es de otra versión", () => {
    expect(parseSettings("{")).toEqual({ ok: false, error: "El archivo no es un JSON válido." });
    expect(parseSettings("[]").ok).toBe(false);
    expect(parseSettings(file({}, { format: "otro" })).ok).toBe(false);
    expect(parseSettings(file({}, { version: 2 }))).toEqual({ ok: false, error: "La versión del archivo no es compatible." });
  });

  it("todo o nada: un valor inválido rechaza el archivo entero", () => {
    for (const bad of [{ language: "de" }, { theme: "claro" }, { accent: "azul" }, { monthlyBudget: -1 }, { dailyBudget: "5" }, { alertAt80: 1 }, { budgets: [{ kind: "x", key: "k", label: "l", monthly: 1 }] }, { budgets: [{ kind: "agent", key: "k", label: "l", monthly: 0 }] }])
      expect(parseSettings(file(bad)).ok, JSON.stringify(bad)).toBe(false);
  });

  it("ignora campos desconocidos y los de GitHub o caché manipulados", () => {
    const r = parseSettings(file({ githubUser: "intruso", githubEmails: ["a@b.c"], githubToken: "x", memoryOnly: true, keepHistory: true, otro: 1, monthlyBudget: 10 }));
    expect(r).toEqual({ ok: true, patch: { language: "en", monthlyBudget: 10 } });
  });

  it("acepta null en los presupuestos, el arcoíris y los campos que falten", () => {
    expect(parseSettings(file({ monthlyBudget: null, accent: "rainbow" }))).toEqual({ ok: true, patch: { language: "en", monthlyBudget: null, accent: "rainbow" } });
  });

  it("rechaza los archivos de más de MAX_FILE_CHARS caracteres sin leerlos", () => {
    const pad = (n: number) => file() + " ".repeat(n - file().length);
    expect(parseSettings(pad(MAX_FILE_CHARS)).ok).toBe(true);
    expect(parseSettings(pad(MAX_FILE_CHARS + 1))).toEqual({ ok: false, error: "El archivo es demasiado grande." });
  });

  it("valores límite: hex de 3 o con letras fuera de rango, importes infinitos y presupuestos mal formados", () => {
    for (const bad of [{ accent: "#fff" }, { accent: "#12345g" }, { accent: "RAINBOW" }, { monthlyBudget: 0 }, { budgets: {} }, { budgets: [{ kind: "agent", key: "", label: "l", monthly: 1 }] }, { budgets: [null] }])
      expect(parseSettings(file(bad)).ok, JSON.stringify(bad)).toBe(false);
    expect(parseSettings('{"format":"agentboard-settings","version":1,"settings":{"monthlyBudget":1e309}}').ok).toBe(false);
  });

  it("las claves __proto__ ni contaminan el prototipo ni cuelan ajustes", () => {
    const text = '{"format":"agentboard-settings","version":1,"settings":{"language":"en","__proto__":{"theme":"oscuro","polluted":true}}}';
    expect(parseSettings(text)).toEqual({ ok: true, patch: { language: "en" } });
    expect(({} as Record<string, unknown>).polluted).toBeUndefined();
  });

  it("sin ningún ajuste conocido no hay nada que importar", () => {
    expect(parseSettings(JSON.stringify({ format: "agentboard-settings", version: 1, settings: { otro: 1 } }))).toEqual({ ok: false, error: "El archivo no contiene ajustes que importar." });
  });
});

describe("resolvePatch", () => {
  const patch = { budgets: [{ kind: "project" as const, key: "/otro/proy", label: "p", monthly: 9 }, { kind: "agent" as const, key: "claude-code", label: "Claude", monthly: 70 }] };
  it("sin proyectos conserva los de este equipo y sustituye los de agente", () => {
    expect(resolvePatch(patch, settings.budgets, false).budgets).toEqual([settings.budgets[0], patch.budgets[1]]);
  });
  it("con proyectos usa los del archivo", () => {
    expect(resolvePatch(patch, settings.budgets, true).budgets).toEqual(patch.budgets);
  });
  it("sin presupuestos en el archivo no los toca", () => {
    expect(resolvePatch({ language: "en" }, settings.budgets, false)).toEqual({ language: "en" });
    expect(hasProjectBudgets(patch)).toBe(true);
    expect(hasProjectBudgets({ language: "en" })).toBe(false);
  });
});
