import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/geist-sans/400.css";
import "@fontsource/geist-sans/500.css";
import "@fontsource/geist-sans/600.css";
import "@fontsource/geist-mono/400.css";
import "@fontsource/geist-mono/500.css";
import "@fontsource/geist-mono/600.css";
import App from "./app/Root";
import { pauseWhileHidden, reflectVisibility } from "./lib/live";
import { queryStore } from "./lib/query";
import { TrayWindow } from "./tray/TrayWindow";
import { RootBoundary } from "./components/ErrorBoundary";
import "./styles/tokens.css";
import "./styles/app.css";

async function start() {
  reflectVisibility(document);
  // Oculta o minimizada, la ventana no vuelve a pedir datos con cada aviso (sí al volver a verse).
  pauseWhileHidden(document, queryStore);
  const params = new URLSearchParams(window.location.search);
  const probe = import.meta.env.DEV && params.get("probe") === "1";
  // En `npm run dev` (o en la build `perf` de medición) desde un navegador, fuera de Tauri, se usan datos de ejemplo.
  const mocked = import.meta.env.DEV || import.meta.env.VITE_MOCK === "1";
  if (mocked && !("__TAURI_INTERNALS__" in window)) {
    const mock = await import("./dev/mock");
    mock.installMocks();
    // `?probe=1` pinta una chapa que delata cualquier desborde (para capturas responsive).
    if (probe) mock.installOverflowProbe();
  }
  // La ventana `panel` de la bandeja carga la misma app con `?panel=1`.
  const isPanel = params.get("panel") === "1";
  // `?perf=1` en la build `perf`: el arnés mide la app y deja los resultados en el documento.
  const harness = import.meta.env.VITE_MOCK === "1" && params.get("perf") === "1" ? await import("./dev/perfHarness") : null;
  const app = <RootBoundary>{isPanel ? <TrayWindow /> : <App />}</RootBoundary>;
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>{harness ? harness.profiled(app) : app}</React.StrictMode>,
  );
  if (harness) await harness.runHarness();
  // Con la sonda, el evento `load` espera al primer pintado: las capturas headless salen ya con datos.
  if (probe) await new Promise((r) => setTimeout(r, 1500));
}

// `await` de nivel de módulo: retrasa `load` hasta que `start()` termina (lo usan las capturas).
await start();
