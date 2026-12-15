// Entrada del panel de la bandeja (`tray.html`): solo carga lo que pinta `TrayWindow`.
import React from "react";
import ReactDOM from "react-dom/client";
import "../styles/base";
import { bootLanguage, safeStorage } from "../lib/boot";
import { reflectVisibility } from "../lib/live";
import { TrayWindow } from "./TrayWindow";
import { RootBoundary } from "../components/ErrorBoundary";

reflectVisibility(document);
// En `npm run dev` (o en la build `perf`) desde un navegador, fuera de Tauri, se usan datos de ejemplo.
const mocked = import.meta.env.DEV || import.meta.env.VITE_MOCK === "1";
if (mocked && !("__TAURI_INTERNALS__" in window)) (await import("../dev/mock")).installMocks();
const { settings, lang } = await bootLanguage(safeStorage());
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RootBoundary>
      <TrayWindow initialLang={lang} initialSettings={settings} />
    </RootBoundary>
  </React.StrictMode>,
);
