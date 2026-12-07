# Mutation testing

El proyecto no tiene Stryker ni `cargo-mutants`, y añadirlos solo para este diff no compensa: se aplicaron mutantes a mano sobre el código del diff, uno a uno (reemplazo literal único), ejecutando solo los tests que lo cubren y restaurando el archivo después de cada uno. Tres tandas, cada una por debajo de 3 min.

**Resultado: 62/62 mutantes muertos (100 %).**

| Tanda | Tests | Mutantes | Muertos | Tiempo |
|---|---|---|---|---|
| TypeScript (`src/lib/ago.ts`, `reflectVisibility` en `src/lib/live.ts`, instalación en `src/main.tsx`) | `ago.test.ts`, `agoTicks.test.ts`, `Ago.test.tsx`, `live.test.ts` | 37 | 37 | 79 s |
| Rust (`webview_visibility` en `src-tauri/src/visibility.rs`) | `cargo test --lib visibility` | 10 | 10 | 167 s |
| CSS (reglas del diff en `src/styles.css`) | `styles-reposo.test.ts`, `styles-grafito.test.ts` | 15 | 15 | 40 s |

| Grupo | Mutantes |
|---|---|
| `agoParts` | `Math.max(1, …)`; `s <= 60`; `m <= 60`; `Math.floor(s / 60)`; `Math.ceil(m / 60)`; `Math.floor(elapsedMs / 1000)`; `n: s + 1` |
| `nextAgoDelay` | segundos: quitar `- raw`, `n - raw`, `n + 2 - raw`; minutos: `+ 31`, `+ 29`, `* MINUTE`; horas: `+ 29`, `+ 31`, `Math.floor(raw / 60)`, `* SECOND`; condición `unit !== "s"`; rama de minutos tomada solo con `"h"` |
| `scheduleAgo` | sin `tick()` en el temporizador; sin reprogramar tras el tic; `ts - Date.now()`; sin `cancel()` al programar (temporizadores duplicados); condición de oculto invertida; oculto sin cancelar; sin `tick()` al volver a visible; sin oyente; programar con el documento oculto (condición invertida y sin condición); baja sin `cancel()`; baja sin quitar el oyente |
| `reflectVisibility` | condición invertida; otro atributo (`data-visible`); sin sincronizar al instalar; sin oyente; baja que no quita el oyente; no instalarlo en `main.tsx` |
| `webview_visibility` | ocultar → `Some(true)`; `PanelLostFocus` → `None`; `CloseToTray` → `None`; `Resized` → `!minimized`, `visible`, `visible \|\| !minimized`, `visible && minimized`, `None`; `Other` → `Some(true)` y `Some(false)` |
| CSS | sin `position: relative`; volver a pintar el anillo con `box-shadow`; `inset: -5px`; `scale(0.75)`; opacidad en reposo `0.25`; duración `2s`; curva `linear`; `box-shadow` en `@keyframes`; pico `scale(1.1)` y opacidad `0.1`; sin la regla de movimiento reducido; `animation-play-state: running`; pausa solo para `*` (sin pseudo-elementos); sin `pointer-events: none`; color `--text-muted` |

Fuera del análisis, sin tests unitarios posibles: `set_webview_visible` (llamada a WebView2 vía `with_webview`, solo en Windows) y sus puntos de llamada en `lib.rs` y `tray.rs`, que dependen de una ventana Tauri real. Se verifican con la medición de CPU en ventana minimizada y con el panel cerrado (tarea 5.3).
