// Entrada del panel de la bandeja (`tray.html`): solo carga lo que pinta `TrayWindow`.
import React from "react";
import ReactDOM from "react-dom/client";
import "../styles/base";
import { bootLanguage, paintInitialTheme, safeStorage } from "../lib/boot";
import { reflectVisibility } from "../lib/live";
import { trackScrollActivity } from "../lib/scrollActivity";
import { TrayWindow } from "./TrayWindow";
import { RootBoundary } from "../components/ErrorBoundary";

reflectVisibility(document);
trackScrollActivity(document);
const storage = safeStorage();
paintInitialTheme(storage, document.documentElement);
// En `npm run dev` (o en la build `perf`) desde un navegador, fuera de Tauri, se usan datos de ejemplo.
const mocked = import.meta.env.DEV || import.meta.env.VITE_MOCK === "1";
if (mocked && !("__TAURI_INTERNALS__" in window)) (await import("../dev/mock")).installMocks();
const { settings, lang } = await bootLanguage(storage);
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RootBoundary>
      <TrayWindow initialLang={lang} initialSettings={settings} />
    </RootBoundary>
  </React.StrictMode>,
);
