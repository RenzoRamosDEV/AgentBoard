/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const host = process.env.TAURI_DEV_HOST;

// https://v2.tauri.app/start/frontend/vite/
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  // La build `perf` usa la variante de React con `Profiler` activo (en producción no mide).
  resolve: mode === "perf" ? { alias: { "react-dom/client": "react-dom/profiling" } } : undefined,
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  // Zona fija en los tests: los golden dependen del día local (y del cambio de hora).
  test: { env: { TZ: "Europe/Madrid" }, setupFiles: ["src/test/setup.ts"] },
}));
