import { describe, expect, it } from "vitest";
import { hasTranslation, resolveLang, loadLanguage, setLang, systemLang, t, tn } from "../i18n";
import { NAV_GROUPS } from "../nav";
import { PERIODS } from "../period";
import { PRESETS } from "../accent";

describe("i18n", () => {
  it("traduce y sustituye variables", async () => {
    await loadLanguage("en");
    setLang("en");
    expect(t("Coste")).toBe("Cost");
    expect(t("{n} errores", { n: 5 })).toBe("5 errors");
    setLang("es");
    expect(t("Coste")).toBe("Coste"); // el español es la clave
    expect(t("{n} errores", { n: 3 })).toBe("3 errores");
  });

  it("tn elige singular o plural según el idioma", async () => {
    setLang("es");
    expect(tn(1, "{n} error", "{n} errores")).toBe("1 error");
    expect(tn(0, "{n} error", "{n} errores")).toBe("0 errores");
    expect(tn(3, "{n} error", "{n} errores")).toBe("3 errores");
    expect(tn(1200, "{n} error", "{n} errores", { n: "1,200" })).toBe("1,200 errores");
    await loadLanguage("en");
    setLang("en");
    expect(tn(1, "{n} error", "{n} errores")).toBe("1 error");
    expect(tn(2, "{n} error", "{n} errores")).toBe("2 errors");
    await loadLanguage("fr");
    setLang("fr");
    // En francés el 0 va en singular.
    expect(tn(0, "{n} error", "{n} errores")).toBe("0 erreur");
    setLang("es");
  });

  it("una clave sin traducir cae al español", async () => {
    await loadLanguage("fr");
    setLang("fr");
    expect(t("clave inexistente 123")).toBe("clave inexistente 123");
    setLang("es");
  });

  it("resolveLang devuelve el idioma del sistema para 'system'", () => {
    expect(["es", "en", "pt", "fr"]).toContain(resolveLang("system"));
    expect(resolveLang("pt")).toBe("pt");
    expect(["es", "en", "pt", "fr"]).toContain(systemLang());
  });
});

/** Literales de texto dentro de las llamadas `t(…)`, `tn(…)` y `msg(…)` (paréntesis equilibrados). */
function extractKeys(source: string): string[] {
  const keys: string[] = [];
  const call = /(?<![\w.$])(?:t|tn|msg)\(/g;
  for (let m = call.exec(source); m; m = call.exec(source)) {
    let depth = 1;
    let i = m.index + m[0].length;
    const start = i;
    let quote: string | null = null;
    for (; i < source.length && depth > 0; i++) {
      const c = source[i];
      if (quote) {
        if (c === "\\") i++;
        else if (c === quote) quote = null;
      } else if (c === '"' || c === "'" || c === "`") quote = c;
      else if (c === "(") depth++;
      else if (c === ")") depth--;
    }
    const span = source.slice(start, i - 1).replace(/\{[^{}]*\}\s*\)?$/, "");
    for (const lit of span.matchAll(/"((?:[^"\\]|\\.)*)"/g)) keys.push(lit[1]);
  }
  return keys;
}

const SOURCES = import.meta.glob(["../../**/*.{ts,tsx}", "!../../**/__tests__/**", "!../../dev/**", "!../i18n.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;

/** Nombres propios que se escriben igual en todos los idiomas. */
const SAME = new Set(["AgentBoard", "GitHub", "Git", "LiteLLM", "models.dev", "Claude", "GPT", "OpenCode", "MCP", "Skills", "Info", "Manual"]);

function allKeys(): string[] {
  const fromCode = Object.values(SOURCES).flatMap(extractKeys);
  const tables = [
    ...NAV_GROUPS.flatMap((g) => [g.label, ...g.items.flatMap((i) => [i.title, i.question])]),
    ...PERIODS.map((p) => p.label),
    ...PRESETS.map((p) => p.name),
  ];
  return [...new Set([...fromCode, ...tables])].filter((k) => k.trim() && !SAME.has(k));
}

describe("extracción de textos", () => {
  it("toma los literales de t() y msg(), también en ternarios, y no las variables", () => {
    expect(extractKeys('t("Hola {n}", { n: x }); t(a ? "Sí" : "No"); msg("Tabla"); t(variable); format("nada")')).toEqual(["Hola {n}", "Sí", "No", "Tabla"]);
    expect(extractKeys('tn(n, "{n} fila", "{n} filas", { n: fmt.int(n) })')).toEqual(["{n} fila", "{n} filas"]);
  });

  it.each(["en", "pt", "fr"] as const)("todas las claves usadas están traducidas en %s", async (lang) => {
    await loadLanguage(lang);
    expect(allKeys().filter((k) => !hasTranslation(lang, k))).toEqual([]);
  });
});
