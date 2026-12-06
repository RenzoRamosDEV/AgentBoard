# Tasks

## 1. Medición de partida

- [x] 1.1 Añadir `docs/perf/medir-cpu-reposo.ps1` (árbol de procesos de `agentboard.exe`, 10 s de estabilización, 30 s de muestra, % sobre núcleos lógicos, modo primer plano y minimizada) y verificar que imprime una cifra con la app abierta
- [x] 1.2 Construir la versión de `main` y medir ventana abierta y minimizada; anotar las cifras «antes»

## 2. Reloj «hace X» sin tics innecesarios

- [x] 2.1 Tests en rojo en `src/lib/__tests__/ago.test.ts` para `agoParts` y `nextAgoDelay` (0 s, 59 s, 60 s, 89 s, 90 s, 59 min 29 s, 59 min 30 s, 2 h 10 min, negativos) y verificar que fallan
- [x] 2.2 Implementar `src/lib/ago.ts` y verificar que los tests pasan
- [x] 2.3 Tests en rojo para un programador de tics con doble de `document` y temporizadores falsos (no programa oculto, recalcula al volver a visible, se da de baja)
- [x] 2.4 Implementar el programador y el componente `<Ago>` en `Topbar.tsx`, quitar `useAgo` de `TopbarView`; verificar tests y que los textos son iguales con `npm run dev`

## 3. Pulso y animaciones en reposo

- [x] 3.1 Tests en rojo que lean `styles.css`: ningún `@keyframes` anima propiedades distintas de `transform`/`opacity`; existe la regla de `prefers-reduced-motion` y la de pausa con `:root[data-hidden]`
- [x] 3.2 Rehacer `.status-dot.on` con anillo `::after` escalado y verificar que los tests pasan y el golden de estilos sigue igual o se regraba justificadamente
- [x] 3.3 Tests en rojo para `reflectVisibility` (marca y desmarca `data-hidden`, baja del listener) e implementarlo en `src/lib/live.ts`, instalado en `src/main.tsx`; verificar tests

## 4. Webviews ocultas sin pintar (Windows)

- [x] 4.1 Tests en rojo en Rust para `webview_visibility` (cierre a bandeja → false, panel pierde foco → false, `Resized` minimizada → false, `Resized` no minimizada → true, otros eventos → None) y verificar que fallan con `cargo test`
- [x] 4.2 Implementar `webview_visibility` y `set_webview_visible` y llamarlos al crear el panel, en `show_panel`, `show_main`, cada `hide()` y en `Resized`; verificar `cargo test` y `cargo clippy`

## 5. Verificación e informe

- [x] 5.1 `npm test` y `npm run build` pasan
- [x] 5.2 Mutación sobre el diff (`src/lib/ago.ts`, `reflectVisibility`, programador de tics, `webview_visibility`) > 95 % o mutantes justificados, en ≤ 3 min; documentar en `mutation-testing.md` del cambio
- [x] 5.3 Construir la rama, medir ventana abierta y minimizada con el mismo script y documentar auditoría + tabla antes/después en `docs/perf/cpu-reposo-interfaz.md`
