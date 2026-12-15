/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import tauriConfig from "./src-tauri/tauri.conf.json" with { type: "json" };

const host = process.env.TAURI_DEV_HOST;
const devCsp = Object.entries(tauriConfig.app.security.devCsp)
  .map(([directive, sources]) => [directive, ...sources].join(" "))
  .join("; ");

// https://v2.tauri.app/start/frontend/vite/
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  // La build `perf` usa la variante de React con `Profiler` activo (en producción no mide).
  resolve: mode === "perf" ? { alias: { "react-dom/client": "react-dom/profiling" } } : undefined,
  clearScreen: false,
  // La carga de módulos funciona sin el fallback de precarga que usa fetch.
  // Dos páginas: la ventana principal y el panel de la bandeja, que solo carga lo suyo.
  build: {
    modulePreload: { polyfill: false },
    assetsInlineLimit: (file) => file.endsWith(".woff2") ? false : undefined,
    rollupOptions: {
      input: {
        main: fileURLToPath(new URL("index.html", import.meta.url)),
        tray: fileURLToPath(new URL("tray.html", import.meta.url)),
      },
    },
  },
  server: {
    // En desarrollo el webview navega directamente a Vite.
    headers: { "Content-Security-Policy": devCsp },
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  // Zona fija en los tests: los golden dependen del día local (y del cambio de hora).
  test: { env: { TZ: "Europe/Madrid" }, setupFiles: ["src/test/setup.ts"] },
}));
