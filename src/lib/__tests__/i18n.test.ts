import { describe, expect, it } from "vitest";
import { hasTranslation, resolveLang, setLang, systemLang, t } from "../i18n";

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

describe("textos del catálogo de precios", () => {
  const texts = [
    "Snapshot",
    "Manual",
    "Local (gratis)",
    "Catálogo: {origen} · actualizado {fecha}",
    "en vivo",
    "en caché",
    "integrado",
    "Actualizar precios",
    "Actualizando…",
    "Precios actualizados.",
    "No se pudieron actualizar los precios: {e}",
  ];

  it.each(["en", "pt", "fr"] as const)("existen en %s", (lang) => {
    expect(texts.filter((k) => !hasTranslation(lang, k))).toEqual([]);
  });

  it.each(["en", "pt", "fr"] as const)("el aviso de modelos sin precio está traducido (%s)", (lang) => {
    const keys = ["1 modelo sin precio ({m}) · {c} llamadas se cuentan a $0.", "{n} modelos sin precio ({m}) · {c} llamadas se cuentan a $0."];
    expect(keys.filter((k) => !hasTranslation(lang, k))).toEqual([]);
  });

  it.each(["en", "pt", "fr"] as const)("no quedan textos de la edición de precios (%s)", (lang) => {
    const removed = [
      "Editado",
      "Sin guardar",
      "Descartar",
      "Restablecer",
      "Precio restablecido.",
      "Precios guardados: los costes ya están recalculados.",
      "Restaurar valores por defecto",
      "Precios por defecto restaurados.",
      "¿Quitar tus {n} precios?",
      "Sí, restaurar",
      "Guardar precios",
      "Importar JSON",
      "+ Añadir modelo",
      "Modelo nuevo",
      "Nombre del modelo, p. ej. kimi-k2",
      "Completar precios",
      "{n} precios importados: revísalos y guarda.",
      "No se pudo importar el archivo: {e}",
      "Los precios deben ser números mayores o iguales que 0.",
      "{campo} de {modelo}",
      "USD por millón de tokens · un cambio recalcula todos los costes al momento",
      "1 modelo sin precio ({m}) · {c} llamadas se cuentan a $0. Escribe su precio abajo y guarda.",
      "{n} modelos sin precio ({m}) · {c} llamadas se cuentan a $0. Escribe su precio abajo y guarda.",
    ];
    expect(removed.filter((k) => hasTranslation(lang, k))).toEqual([]);
  });

  it("ya no quedan los textos de los precios por defecto sin usar", () => {
    expect(hasTranslation("en", "Por defecto")).toBe(false);
    expect(hasTranslation("en", "Ver también los {n} modelos con precio por defecto que no has usado")).toBe(false);
  });
});

