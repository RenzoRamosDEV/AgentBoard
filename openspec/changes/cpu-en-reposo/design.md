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

No hay `backdrop-filter`, `filter: blur` animado ni `requestAnimationFrame` en bucle fuera de `src/dev/`.

Los tests corren en Node sin DOM: los estilos se verifican leyendo `styles.css` (como `charts.test.ts`) y la lógica con funciones puras y dobles de `document`.

## Goals / Non-Goals

**Goals:**
- Quitar el repintado continuo del pulso (alto) y el re-render por segundo de la barra (medio).
- Parar todo trabajo periódico de la interfaz con el documento oculto.

**Non-Goals:**
- Cambiar el intervalo de 30 s de «Hoy en directo» (ya respeta la visibilidad y su coste en reposo es despreciable).
- Reducir la RAM de WebView2 o tocar el backend.

## Decisions

1. **Pulso con pseudo-elemento escalado.** `.status-dot` pasa a `position: relative`; el anillo estático de 3 px se mantiene con `box-shadow` sin animar. El `::after` es un círculo relleno de 20 px (8 + 2·6) con el color al 5 % detrás del punto, animado de `scale(14/20)` + opacidad equivalente al 20 % → `scale(1)` + opacidad al 5 %, ida y vuelta (`50%` keyframe), 1,8 s `ease-in-out infinite`. Solo `transform`/`opacity`: el compositor lo interpola sin repintar. *Alternativa descartada:* `will-change: box-shadow` (sigue repintando); `steps()` o menos iteraciones (cambia el aspecto).
   - Color: `::after` con `background: var(--good)` y `opacity` 0,20 → 0,05; el anillo resultante coincide con `color-mix(var(--good) 20 %/5 %, transparent)` sobre el fondo.
2. **Movimiento reducido** con `@media (prefers-reduced-motion: reduce) { .status-dot.on::after { animation: none; } }`; el anillo estático de 3 px (box-shadow sin animar) queda visible.
3. **Pausa con documento oculto vía atributo raíz.** Un ayudante puro `reflectVisibility(doc)` en `src/lib/live.ts` pone/quita `data-hidden` en `doc.documentElement` según `doc.visibilityState` y escucha `visibilitychange`; devuelve la función de baja. CSS: `:root[data-hidden] *, :root[data-hidden] *::after { animation-play-state: paused !important; }`. Se instala en `src/main.tsx`. *Alternativa:* depender de que Chromium no produzca fotogramas oculto — es lo habitual, pero el atributo lo garantiza y además es verificable con tests. Se mide con la ventana minimizada para confirmar que WebView2 reporta `hidden` al minimizar; si no, se documenta en la medición.
4. **Reloj relativo puro + componente aislado.** Nuevo `src/lib/ago.ts`:
   - `agoParts(elapsedMs)` → `{ unit: "s"|"min"|"h", n }` con los redondeos actuales (`s = round(ms/1000)`, `m = round(s/60)`, `h = round(m/60)`).
   - `nextAgoDelay(elapsedMs)` → ms hasta que `agoParts` cambie: se busca el siguiente instante en que cambia el valor redondeado (para `s`: siguiente frontera de medio segundo; para `min`: siguiente `s` entero donde `round(s/60)` cambia; para `h`: siguiente minuto entero donde `round(m/60)` cambia), mínimo 1 s cuando el cambio cae dentro del mismo segundo.
   - `Topbar.tsx`: `useAgo` se sustituye por `<Ago ts>` (memo) que usa `setTimeout(nextAgoDelay)` encadenado, se suspende con `visibilitychange` a oculto y recalcula al volver. `TopbarView` ya no tiene estado que cambie por tiempo.
   - Los textos siguen pasando por `t("hace {n} s"|…)`.
5. **Medición** con un script PowerShell en `docs/perf/` que localiza `agentboard.exe`, recorre sus descendientes (`Win32_Process.ParentProcessId`), espera 10 s, toma `TotalProcessorTime` de todos, espera 30 s, vuelve a tomarlo y divide el delta entre `30 s × núcleos lógicos`. Se ejecuta con la build de `main` y la de la rama, ventana en primer plano y minimizada (minimizada vía `ShowWindow` desde el script).

## Risks / Trade-offs

- [El anillo animado con opacidad no coincide píxel a píxel con `color-mix`] → El fondo de la tarjeta es opaco y uniforme; mezclar `--good` con opacidad α sobre él da el mismo color que `color-mix(--good α, transparent)`. Se compara visualmente con `npm run dev`.
- [WebView2 no marca el documento como oculto al minimizar] → Chromium tampoco produce fotogramas en ese caso si la ventana no es visible; la medición minimizada lo revela y se documenta.
- [Build completa de Tauri no viable en el entorno] → Se mide con el ejecutable de release (`cargo build --release` vía `npm run tauri build -- --no-bundle`) o se documenta el script para que lo ejecute el usuario, sin inventar cifras.
- [Tic encadenado con `setTimeout` deriva] → Cada tic recalcula con `Date.now()`; la deriva no acumula.
