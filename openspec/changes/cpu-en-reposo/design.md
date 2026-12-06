# Design

## Context

Auditoría de `src/` (lectura de código; `src/dev/` excluido porque solo se carga en desarrollo):

| Archivo:línea | Frecuencia | Qué repinta/recalcula | Impacto |
| --- | --- | --- | --- |
| `src/styles.css:523-524` `.status-dot.on` `animation: pulse 1.8s infinite` sobre `box-shadow` | cada fotograma (~60 Hz) mientras hay una sesión activa | repintado del punto y su capa en el hilo principal + composición en el proceso GPU | alto |
| `src/components/Topbar.tsx:36` `setInterval(…, 1000)` en `useAgo` | 1 Hz, siempre (también oculta) | re-render de toda `TopbarView` (selectores, listas de agentes/proyectos) + repintado del texto | medio |
| `src/views/TodayLive.tsx:56` `setInterval(…, 30_000)` | cada 30 s, solo visible (`whenVisible`) | 4 consultas al backend y re-render de la tarjeta | bajo |
| `src/App.tsx:99` `setTimeout(…, 2500)` | una vez por aviso `data:changed` | quita el resalte «en vivo» | ninguno en reposo |
| `src/components/DataTable.tsx:95` `requestAnimationFrame` | solo durante scroll | ventana virtual de filas | ninguno en reposo |
| `src/views/Pricing.tsx:179` `setTimeout` | una vez tras guardar | aviso | ninguno |
| `src/styles.css:550,552` degradados de cards y menú (PR #20) | estáticos, sin `animation`/`transition` | se pintan una vez | ninguno |
| `src/lib/live.ts` listeners `data:changed`, `ingest://done`, `panel-shown` | solo por evento del backend | invalidación de consultas | ninguno en reposo |

Medición de v2.0.1 instalada (12 núcleos, sesión activa): 3,3 % en primer plano y 3,5 % minimizada. Desglose de 20 s en primer plano: proceso GPU 4,2 s de CPU, renderer del panel de la bandeja (oculto, 40 MB) 2,5 s, renderer de la ventana principal 0,55 s, backend 0,06 s. Causa raíz adicional: wry solo llama a `ICoreWebView2Controller::SetIsVisible` al crear la webview; el panel se crea con la ventana oculta pero su webview queda visible, y al minimizar u ocultar ventanas nada la marca como no visible. Chromium sigue produciendo fotogramas (el pulso de «Hoy en directo» del panel a ritmo completo) y `document.visibilityState` nunca pasa a `hidden`.

No hay `backdrop-filter`, `filter: blur` animado ni `requestAnimationFrame` en bucle fuera de `src/dev/`.

Los tests corren en Node sin DOM: los estilos se verifican leyendo `styles.css` (como `charts.test.ts`) y la lógica con funciones puras y dobles de `document`.

## Goals / Non-Goals

**Goals:**
- Quitar el repintado continuo del pulso (alto) y el re-render por segundo de la barra (medio).
- Parar todo trabajo periódico de la interfaz con el documento oculto.

**Non-Goals:**
- Cambiar el intervalo de 30 s de «Hoy en directo» (ya respeta la visibilidad y su coste en reposo es despreciable).
- Reducir la RAM de WebView2 o tocar la ingesta del backend.

## Decisions

1. **Pulso con pseudo-elemento escalado.** `.status-dot` pasa a `position: relative` y pierde el `box-shadow`; el anillo es solo un `::after` (`inset: -6px`, círculo de 20 px en `var(--good)`, `pointer-events: none`) que en reposo está a `scale(0.7)` + `opacity: 0.2` (anillo de 3 px al 20 %) y en el pico del keyframe a `scale(1)` + `opacity: 0.05` (6 px al 5 %), 1,8 s `ease-in-out infinite`. El punto sólido queda encima. Mantener además el `box-shadow` estático duplicaría el anillo (≈36 % en reposo), así que se elimina. Solo `transform`/`opacity`: el compositor lo interpola sin repintar. *Alternativa descartada:* `will-change: box-shadow` (sigue repintando); `steps()` o menos iteraciones (cambia el aspecto).
   - Color: `var(--good)` con opacidad α sobre el fondo opaco equivale a `color-mix(var(--good) α, transparent)`.
2. **Movimiento reducido** con `@media (prefers-reduced-motion: reduce) { .status-dot.on::after { animation: none; } }`; el `::after` queda en su estado de reposo (anillo de 3 px al 20 %).
3. **Pausa con documento oculto vía atributo raíz.** Un ayudante puro `reflectVisibility(doc)` en `src/lib/live.ts` pone/quita `data-hidden` en `doc.documentElement` según `doc.visibilityState` y escucha `visibilitychange`; devuelve la función de baja. CSS: `:root[data-hidden] *, :root[data-hidden] *::after { animation-play-state: paused !important; }`. Se instala en `src/main.tsx`. *Alternativa:* depender de que Chromium no produzca fotogramas oculto — es lo habitual, pero el atributo lo garantiza y además es verificable con tests. Se mide con la ventana minimizada para confirmar que WebView2 reporta `hidden` al minimizar; si no, se documenta en la medición.
4. **Reloj relativo puro + componente aislado.** Nuevo `src/lib/ago.ts`:
   - `agoParts(elapsedMs)` → `{ unit: "s"|"min"|"h", n }` con los redondeos actuales (`s = round(ms/1000)`, `m = round(s/60)`, `h = round(m/60)`).
   - `nextAgoDelay(elapsedMs)` → ms hasta que `agoParts` cambie: se busca el siguiente instante en que cambia el valor redondeado (para `s`: siguiente frontera de medio segundo; para `min`: siguiente `s` entero donde `round(s/60)` cambia; para `h`: siguiente minuto entero donde `round(m/60)` cambia), mínimo 1 s cuando el cambio cae dentro del mismo segundo.
   - `Topbar.tsx`: `useAgo` se sustituye por `<Ago ts>` (memo) que usa `setTimeout(nextAgoDelay)` encadenado, se suspende con `visibilitychange` a oculto y recalcula al volver. `TopbarView` ya no tiene estado que cambie por tiempo.
   - Los textos siguen pasando por `t("hace {n} s"|…)`.
5. **Visibilidad de la webview desde el backend (Windows).** Función pura `webview_visibility(evento, minimizada) -> Option<bool>` en `src-tauri/src/tray.rs` (o módulo `visibility.rs`) que decide, para cada evento de ventana relevante (ocultar por cierre, ocultar por foco perdido del panel, `Resized` con la ventana minimizada o no), si hay que marcar la webview visible o no; y `set_webview_visible(&WebviewWindow, bool)` que en Windows hace `with_webview(|w| unsafe { w.controller().SetIsVisible(v) })` y en otras plataformas no hace nada. Se llama: tras crear el panel (false), en `show_panel` antes de `show()` (true), en cada `hide()` (false), en `show_main` (true) y en `WindowEvent::Resized` según `is_minimized()`. *Alternativa descartada:* detectar minimizado/oculto en el frontend con eventos de ventana de Tauri — solo pausaría lo que el código pausa explícitamente, mientras que `SetIsVisible(false)` hace que Chromium deje de pintar y estrangule temporizadores para todo el documento y activa `visibilitychange`, que la decisión 3 ya aprovecha. *Alternativa descartada:* feature `unstable` de Tauri (`Webview::hide`).
6. **Medición** con un script PowerShell en `docs/perf/` que localiza `agentboard.exe`, recorre sus descendientes (`Win32_Process.ParentProcessId`), espera 10 s, toma `TotalProcessorTime` de todos, espera 30 s, vuelve a tomarlo y divide el delta entre `30 s × núcleos lógicos`. Se ejecuta con la build de `main` y la de la rama, ventana en primer plano y minimizada (minimizada vía `ShowWindow` desde el script).

## Risks / Trade-offs

- [El anillo animado con opacidad no coincide píxel a píxel con `color-mix`] → El fondo de la tarjeta es opaco y uniforme; mezclar `--good` con opacidad α sobre él da el mismo color que `color-mix(--good α, transparent)`. Se compara visualmente con `npm run dev`.
- [WebView2 no marca el documento como oculto al minimizar/ocultar] → Confirmado en la medición; lo resuelve la decisión 5.
- [`SetIsVisible(false)` al minimizar retrasa el primer pintado al restaurar] → Se pinta en el primer fotograma tras `SetIsVisible(true)`; es el comportamiento estándar de los navegadores con pestañas en segundo plano.
- [Build completa de Tauri no viable en el entorno] → Se mide con el ejecutable de release (`cargo build --release` vía `npm run tauri build -- --no-bundle`) o se documenta el script para que lo ejecute el usuario, sin inventar cifras.
- [Tic encadenado con `setTimeout` deriva] → Cada tic recalcula con `Date.now()`; la deriva no acumula.
