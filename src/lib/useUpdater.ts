import { useEffect, useSyncExternalStore } from "react";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { createUpdater, updatesEnabled } from "./updater";

const updater = createUpdater({
  check: () => check(),
  relaunch,
  log: (e) => console.error("agentboard: no se pudo actualizar", e),
});

/** Estado del aviso de actualización; comprueba una vez al montar la app. */
export function useUpdater() {
  const state = useSyncExternalStore(updater.subscribe, updater.getState);
  useEffect(() => {
    if (updatesEnabled(import.meta.env.DEV, window)) void updater.start();
  }, []);
  return { state, install: updater.install, dismiss: updater.dismiss, retry: updater.retry };
}
