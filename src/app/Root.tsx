import { listen } from "@tauri-apps/api/event";
import type { Listen } from "../lib/live";
import { AppShell } from "./App";
import { DETAILS, SCREENS } from "./screens";

/** `localStorage` puede no existir o fallar (almacenamiento bloqueado). */
function browserStorage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

/** La app real: pantallas del registro, eventos de Tauri y `localStorage`. */
export default function App() {
  return <AppShell screens={SCREENS} details={DETAILS} listen={listen as Listen} storage={browserStorage()} />;
}
