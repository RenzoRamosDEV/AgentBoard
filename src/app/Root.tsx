import { listen } from "@tauri-apps/api/event";
import type { Settings } from "../lib/api";
import type { Lang } from "../lib/i18n";
import type { Listen } from "../lib/live";
import { AppShell } from "./App";
import { DETAILS, SCREENS } from "./screens";

/** `localStorage` puede no existir o fallar (almacenamiento bloqueado). */
export function browserStorage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

/** La app real: pantallas del registro, eventos de Tauri y `localStorage`. */
export default function App(props: { initialSettings: Settings | null; initialLang: Lang; storage: Storage | null }) {
  return <AppShell screens={SCREENS} details={DETAILS} listen={listen as Listen} {...props} />;
}
