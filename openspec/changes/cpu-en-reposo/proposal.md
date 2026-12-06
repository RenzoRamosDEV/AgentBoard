# Proposal

## Why

Con la ventana abierta y sin tocar nada, AgentBoard v2.0.1 en Windows gasta ~4 % de CPU total (12 núcleos): proceso GPU de WebView2 ~1,9 %, renderer ~1,0 %, resto de procesos WebView2 ~1 %; el backend está en ~0 %. La interfaz se repinta y re-renderiza sin que cambie nada visible, y en reposo el consumo debería acercarse a 0 %.

## What Changes

- El pulso del punto de estado de «Hoy en directo» (`.status-dot.on`) deja de animar `box-shadow` (repintado en cada fotograma) y pasa a animar solo `transform` y `opacity` en un anillo, con la misma duración (1,8 s), curva, color y tamaños (anillo de 3 px → 6 px).
- Con `prefers-reduced-motion: reduce` el pulso no se anima (anillo estático de 3 px).
- Con el documento oculto (ventana oculta o minimizada) las animaciones CSS infinitas quedan en pausa.
- El texto «hace X» de la barra superior deja de re-renderizar toda la barra cada segundo: se aísla en su propio componente, programa el siguiente tic justo cuando el texto cambiaría y no programa ninguno con la ventana oculta (al volver se recalcula).
- Se documenta la auditoría de todo lo que repinta o recalcula en reposo y la medición de CPU antes/después (ventana abierta y minimizada).
- Sin cambios visibles: mismos textos, colores, degradados y tiempos.

## Capabilities

### New Capabilities

### Modified Capabilities
- `rendimiento`: se añaden requisitos de interfaz sin trabajo en reposo (animaciones solo de composición, pausa con la ventana oculta, movimiento reducido y reloj relativo sin tics innecesarios) y de medición documentada de la CPU en reposo.

## Impact

- `src/styles.css`: regla del punto de estado, `@keyframes pulse`, reglas de movimiento reducido y de pausa con documento oculto.
- `src/components/Topbar.tsx`: `useAgo` sustituido por un componente de texto relativo aislado.
- Nuevo módulo puro en `src/lib/` para el texto «hace X» y el cálculo del siguiente tic, y un ayudante que refleja la visibilidad del documento en el elemento raíz.
- `src/main.tsx` (o punto de arranque equivalente): instalación del reflejo de visibilidad.
- Tests Vitest nuevos en `src/lib/__tests__/` y `src/components/__tests__/`.
- `docs/perf/`: auditoría y tabla de CPU antes/después.
- Sin cambios en el backend Rust, APIs ni dependencias.
