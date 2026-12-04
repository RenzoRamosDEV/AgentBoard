import { describe, expect, it } from "vitest";
import { resolveLang, setLang, systemLang, t } from "../i18n";
import { GROUPS, SECTIONS } from "../sections";

describe("i18n", () => {
  it("traduce y sustituye variables", () => {
    setLang("en");
    expect(t("Coste")).toBe("Cost");
    expect(t("{n} llamadas", { n: 5 })).toBe("5 calls");
    setLang("es");
    expect(t("Coste")).toBe("Coste"); // el español es la clave
    expect(t("{n} llamadas", { n: 3 })).toBe("3 llamadas");
  });

  it("una clave sin traducir cae al español", () => {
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

describe("textos del panel", () => {
  // Nombres propios que se escriben igual en todos los idiomas.
  const same = /^[A-Za-z &]+$/;
  const english = new Set(SECTIONS.filter((s) => s.nav == null && same.test(s.title) && s.id !== "overview" && s.id !== "projects").map((s) => s.title));

  it.each(["en", "pt", "fr"] as const)("los grupos y apartados están traducidos (%s)", (lang) => {
    setLang(lang);
    const names = [...GROUPS.map((g) => g.title), ...SECTIONS.map((s) => s.nav ?? s.title)].filter((n) => !english.has(n));
    expect(names.filter((n) => t(n) === n)).toEqual([]);
    setLang("es");
  });

  it.each([
    ["en", "All local"],
    ["pt", "Tudo local"],
    ["fr", "Tout en local"],
  ] as const)("el aviso de datos locales no habla de memoria (%s)", (lang, expected) => {
    setLang(lang);
    expect(t("Todo en local")).toBe(expected);
    expect(t("se guardan en settings.json")).not.toBe("se guardan en settings.json");
    setLang("es");
  });
});
