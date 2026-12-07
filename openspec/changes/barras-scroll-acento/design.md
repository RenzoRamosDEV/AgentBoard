# Design

## Context

`src/styles.css` no tiene ninguna regla de scrollbar. Los contenedores con scroll son `.sidebar` (`overflow-y: auto`), `.main` (`overflow-y: auto`), `.checklist.scroll` y `.palette-list`, además del documento. El acento está en `--accent: #f2a33a` (línea 25). La app corre en WebView2 (Chromium) en Windows y en WebKitGTK en Linux. Ya existe `src/components/__tests__/styles-grafito.test.ts`, que lee `styles.css` como texto y comprueba declaraciones con el helper `declarations(source, selector)`.

## Goals / Non-Goals

**Goals:**
- Un único bloque global, con selectores universales, que cubra todos los contenedores actuales y futuros.
- Tests que fijen los valores en el mismo archivo de tests de estilos que ya existe.

**Non-Goals:**
- Barras overlay o que solo aparecen en hover.
- Scroll personalizado con JS.

## Decisions

1. **Usar `::-webkit-scrollbar` como mecanismo principal.** Es la única vía en Chromium/WebKit para fijar 6px exactos, quitar las flechas (`::-webkit-scrollbar-button { display: none; width: 0; height: 0; }`) y hacer transparentes el carril y la esquina. `scrollbar-width: thin` en Chromium deja un grosor de ~11px que el autor no controla.
2. **Propiedades estándar solo como fallback**, dentro de `@supports not selector(::-webkit-scrollbar) { * { scrollbar-width: thin; scrollbar-color: var(--accent) transparent; } }`. En Chromium ≥121, si un elemento tiene `scrollbar-width` o `scrollbar-color`, se ignoran las reglas `::-webkit-scrollbar`. Declararlas globalmente desharía la decisión 1. Alternativa descartada: declararlas sin condición, porque perdería los 6px y volverían las flechas en WebView2.
3. **Thumb en reposo con `color-mix(in srgb, var(--accent) 70%, transparent)`, hover con `var(--accent)`.** Así el color se deriva del token sin crear variables nuevas. WebView2 y WebKitGTK actuales soportan `color-mix`. Alternativa descartada: `opacity` en el pseudo-elemento, que no está soportado.
4. **`border-radius: 3px`**, la mitad del grosor, para que el thumb sea una cápsula.
5. **Tests en `styles-grafito.test.ts`**, reutilizando `declarations()` para las reglas de primer nivel. Un helper pequeño extrae el cuerpo de `@supports not selector(::-webkit-scrollbar)` y comprueba que `scrollbar-width`/`scrollbar-color` solo aparecen ahí. Otro comprueba que el bloque de scrollbar no contiene literales de color (hex, `rgb(`, `hsl(`).

## Risks / Trade-offs

- [Que alguna regla existente tenga `scrollbar-width`/`scrollbar-color` y anule el estilo WebKit] → Hoy no hay ninguna. El test comprueba que no aparezcan fuera del fallback.
- [Que la verificación visual en WebView2 no sea automatizable] → Los tests fijan el CSS. La verificación final con `npm run tauri dev` queda como tarea manual.
