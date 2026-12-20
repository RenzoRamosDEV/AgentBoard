import React from "react";
import ReactDOM from "react-dom/client";
import "./styles/base";
import App, { browserStorage } from "./app/Root";
import { bootLanguage, paintInitialTheme } from "./lib/boot";
import { pauseWhileHidden, reflectVisibility } from "./lib/live";
import { trackScrollActivity } from "./lib/scrollActivity";
import { queryStore } from "./lib/query";
import { afterFirstPaint } from "./lib/ready";
import { invoke } from "@tauri-apps/api/core";
import { RootBoundary } from "./components/ErrorBoundary";

async function start() {
  reflectVisibility(document);
  trackScrollActivity(document);
  const storage = browserStorage();
  paintInitialTheme(storage, document.documentElement);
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
  // `?perf=1` en la build `perf`: el arnés mide la app y deja los resultados en el documento.
  const harness = import.meta.env.VITE_MOCK === "1" && params.get("perf") === "1" ? await import("./dev/perfHarness") : null;
  const { settings, lang } = await bootLanguage(storage);
  const app = (
    <RootBoundary>
      <App initialSettings={settings} initialLang={lang} storage={storage} />
    </RootBoundary>
  );
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>{harness ? harness.profiled(app) : app}</React.StrictMode>,
  );
  // El backend enseña la ventana recreada (tras liberarla en la bandeja) cuando ya está pintada.
  if ("__TAURI_INTERNALS__" in window) afterFirstPaint(requestAnimationFrame, () => void invoke("main_ready").catch(() => undefined));
  if (harness) await harness.runHarness();
  // Con la sonda, el evento `load` espera al primer pintado: las capturas headless salen ya con datos.
  if (probe) await new Promise((r) => setTimeout(r, 1500));
}

// `await` de nivel de módulo: retrasa `load` hasta que `start()` termina (lo usan las capturas).
await start();
