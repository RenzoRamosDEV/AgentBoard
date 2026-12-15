// Arranque común de la ventana principal y del panel: ajustes e idioma activo (solo ese se carga).
import { api, type Settings } from "./api";
import { loadLanguage, resolveLang, setLang, storedLang, type Lang } from "./i18n";

/** `localStorage` puede no existir o fallar (almacenamiento bloqueado). */
export function safeStorage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export async function bootLanguage(storage: Storage | null): Promise<{ settings: Settings | null; lang: Lang }> {
  const settings = await api.settings().catch(() => null);
  const preferred = resolveLang(settings?.language ?? storedLang(storage));
  const lang = await loadLanguage(preferred).then(() => preferred, () => "es" as const);
  setLang(lang);
  document.documentElement.lang = lang;
  return { settings, lang };
}
