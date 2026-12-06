# Tasks

## 1. Barras de scroll en color de acento

- [x] 1.1 Añadir a `src/components/__tests__/styles-grafito.test.ts` tests que fallen (Red) para: `::-webkit-scrollbar` con width/height 6px; thumb con `color-mix(in srgb, var(--accent) 70%, transparent)` y `border-radius: 3px`; thumb:hover con `var(--accent)` sin cambiar el grosor; track y corner transparentes; button con `display: none`, width 0 y height 0; `scrollbar-width`/`scrollbar-color` solo dentro de `@supports not selector(::-webkit-scrollbar)` (con `thin` y `var(--accent) transparent`); sin literales de color en el bloque. Verificar con `npm test`, donde los nuevos tests deben fallar.
- [x] 1.2 Añadir el bloque global de scrollbar al final de `src/styles.css`, con un comentario de cabecera y sin tocar otras reglas. Verificar con `npm test`: todos los tests pasan (Green).
- [x] 1.3 Refactorizar los helpers de test si hace falta, y ejecutar mutation testing manual sobre el bloque nuevo (cambiar cada valor y confirmar que algún test falla). Verificar que no sobrevive ningún mutante, o justificar los que sobrevivan.

## 2. Verificación integrada

- [ ] 2.1 Comprobar visualmente con `npm run tauri dev` que el scroll del panel lateral y del área principal es una línea naranja de 6px, sin flechas ni carril gris, y que en hover se vuelve opaca.
