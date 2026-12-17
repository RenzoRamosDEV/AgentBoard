/**
 * Traducciones: la clave es el texto en español (el idioma de origen) y cada diccionario
 * lo traduce. `{n}` y similares son variables. Si falta una traducción se muestra el español.
 */
import { createContext, useContext } from "react";

export type Lang = "es" | "en" | "pt" | "fr";
export type LangSetting = Lang | "system";

export const LANGS: { value: LangSetting; label: string }[] = [
  { value: "system", label: "Sistema" },
  { value: "es", label: "Español" },
  { value: "en", label: "English" },
  { value: "pt", label: "Português" },
  { value: "fr", label: "Français" },
];

export const LOCALES: Record<Lang, string> = { es: "es-ES", en: "en-US", pt: "pt-BR", fr: "fr-FR" };

/** Idioma del sistema, si es uno de los soportados; si no, inglés. */
export function systemLang(): Lang {
  // `navigator` no existe fuera del navegador (p. ej. en los tests con Node < 21).
  const lang = typeof navigator !== "undefined" ? navigator.language : "";
  const code = (lang || "en").slice(0, 2).toLowerCase();
  return code === "es" || code === "pt" || code === "fr" ? code : "en";
}

export const resolveLang = (setting: LangSetting): Lang => (setting === "system" ? systemLang() : setting);

const LANG_KEY = "language";

/** Recurre al idioma recordado en el equipo si los ajustes no están disponibles. */
export function storedLang(storage: Pick<Storage, "getItem"> | null): LangSetting {
  try {
    const saved = storage?.getItem(LANG_KEY);
    return LANGS.find(({ value }) => value === saved)?.value ?? "system";
  } catch {
    return "system";
  }
}

export function rememberLang(lang: LangSetting, storage: Pick<Storage, "setItem"> | null) {
  try {
    storage?.setItem(LANG_KEY, lang);
  } catch {
    // sin almacenamiento
  }
}

type Dict = Record<string, string>;
type TranslatedLang = Exclude<Lang, "es">;

const loaders = {
  en: () => import("./locales/en"),
  pt: () => import("./locales/pt"),
  fr: () => import("./locales/fr"),
};
const dictionaries: Partial<Record<TranslatedLang, Dict>> = {};

/** Prepara el diccionario sin cambiar el idioma de la interfaz. */
export async function loadLanguage(lang: Lang): Promise<void> {
  if (lang !== "es" && !dictionaries[lang]) {
    dictionaries[lang] = (await loaders[lang]()).default;
  }
}

let current: Lang = "es";
/** Activa un idioma ya preparado por loadLanguage. */
export const setLang = (l: Lang) => {
  current = l;
};
export const getLang = () => current;

/** Marca un texto como clave de traducción que se traduce más tarde con `t(variable)`. */
export const msg = <K extends string>(key: K): K => key;

/** El idioma tiene traducción propia para `key` (el español es la clave y no la necesita). */
export const hasTranslation = (lang: TranslatedLang, key: string) => Object.hasOwn(dictionaries[lang] ?? {}, key);

/** Traduce `key` (texto en español) al idioma activo y sustituye `{var}`. */
export function t(key: string, vars?: Record<string, string | number>): string {
  const dict = current === "es" ? undefined : dictionaries[current];
  let s = dict && Object.hasOwn(dict, key) ? dict[key] : key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}

const pluralRules: Partial<Record<Lang, Intl.PluralRules>> = {};

/**
 * `t` con singular y plural: elige `one` u `other` según `count` y las reglas del idioma activo
 * (en francés el 0 también va en singular) y sustituye `{n}` por `count`, salvo que `vars` traiga
 * su propio `n` ya formateado (p. ej. `fmt.int(count)`). Las dos formas son claves en español.
 */
export function tn(count: number, one: string, other: string, vars?: Record<string, string | number>): string {
  const rules = (pluralRules[current] ??= new Intl.PluralRules(LOCALES[current]));
  return t(rules.select(count) === "one" ? one : other, { n: count, ...vars });
}

export const LangContext = createContext<Lang>("es");

/** `t` que fuerza el rerender al cambiar el idioma (el contexto solo sirve como señal). */
export function useT() {
  useContext(LangContext);
  return t;
}
