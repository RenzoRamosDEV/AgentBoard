# Tasks

## 1. Backend: quitar `theme` de las preferencias (Rust)

- [x] 1.1 En `src-tauri/src/settings.rs`, actualizar el test `presupuesto_persiste` para que ya no fije ni compruebe `theme` (quitar `theme: "light".into()` del `Settings` literal, quitar `theme` de la tupla comprobada, y quitar el caso que esperaba que `theme: "neon"` fallara la validación) y verificar que falla al compilar/ejecutar mientras el campo siga existiendo con su validación actual (`cargo test --manifest-path src-tauri/Cargo.toml settings::`).
- [x] 1.2 Quitar el campo `theme: String` de `struct Settings`, su línea de validación en `validate()` y la asignación `theme: default_theme()` en `Default for Settings`; renombrar `default_theme()` a `default_system()` (sigue usándose para `language`). Verificar con `cargo test --manifest-path src-tauri/Cargo.toml settings::` que los tests de `settings.rs` pasan, incluidos `ajustes_antiguos_se_leen_sin_los_campos_nuevos` y `solo_memoria_esta_desactivado_por_defecto_y_se_guarda` (que siguen escribiendo `"theme":"dark"` en el JSON crudo y deben seguir cargando sin error, ignorando ese campo).
- [x] 1.3 Verificar con `cargo build --manifest-path src-tauri/Cargo.toml` que el backend compila sin warnings nuevos.

## 2. Frontend: tipos y estado de ajustes

- [x] 2.1 En `src/lib/__tests__/cache.test.ts`, quitar `theme: "system"` del objeto `base` y la aserción `isDirty({ ...base, theme: "dark" }, base)`; verificar que `npx vitest run src/lib/__tests__/cache.test.ts` falla mientras `isDirty` siga comparando `theme` (TypeScript se queja de la propiedad que ya no existe en `Settings`).
- [x] 2.2 Quitar el tipo `Theme` y el campo `theme` de `Settings` en `src/lib/api.ts`; quitar la comparación `draft.theme !== saved.theme` de `isDirty` en `src/lib/cache.ts`; quitar `theme: "system"` del mock de ajustes en `src/dev/mock.ts`. Verificar que `npx vitest run src/lib/__tests__/cache.test.ts` pasa y que `tsc -b` no reporta el campo `theme` en ningún otro archivo (fallará señalando los sitios de la tarea 3).

## 3. Frontend: quitar la aplicación del tema y la pestaña Tema

- [x] 3.1 Borrar `src/lib/theme.ts` y quitar su import (`applyTheme`, `storedTheme`) y usos en `src/App.tsx`: quitar `theme: storedTheme()` del estado inicial de `settings` y el `useEffect(() => applyTheme(settings.theme), [settings.theme])`. Verificar con `tsc -b` que `App.tsx` ya no referencia el módulo borrado.
- [x] 3.2 Borrar `src/components/__tests__/SettingsDialog.test.tsx` (solo cubre la miniatura de tema que desaparece).
- [x] 3.3 En `src/components/SettingsDialog.tsx`, quitar `THEMES`, el componente `Preview`, el componente `ThemeCard`, la entrada `{ id: "tema", label: "Tema" }` de `TABS` y la sección `{tab === "tema" && (...)}`; ajustar el `useState<Tab>` inicial si apuntaba a `"tema"` (pasa a `"idioma"`). Verificar con `npx vitest run src/components` y una revisión visual rápida (`npm run dev`, abrir Ajustes) que el diálogo muestra Idioma, Datos y Exportar sin pestaña Tema.

## 4. Frontend: logo único y limpieza de assets

- [x] 4.1 En `src/components/Sidebar.tsx`, quitar el `<img className="brand-logo logo-light">` y sus imports (`brand-light-132.png`, `brand-light-264.png`); el logo oscuro (`logo-dark`) queda siempre visible sin la clase condicional.
- [x] 4.2 Borrar `src/assets/brand-light-132.png` y `src/assets/brand-light-264.png`. Verificar con `npm run build` que no quedan imports rotos hacia esos archivos.

## 5. Estilos: quitar el modo claro del CSS y sus tests

- [x] 5.1 En `src/components/__tests__/styles-grafito.test.ts`, quitar la constante `LIGHT`, la clave `light` del test de golden (`seriesTokens(LIGHT)`), la entrada `[LIGHT]` del objeto `palette`, y reducir cada `it.each([DARK, LIGHT])` (incluida la tabla `[[DARK, "#f2a33a"], [LIGHT, "#20b0f0"]]` de `--card-edge`) a solo `DARK`. Verificar que `npx vitest run src/components/__tests__/styles-grafito.test.ts` falla señalando que el CSS todavía trae el bloque de modo claro (el test de golden ya no debe pedir la clave `light`).
- [x] 5.2 Actualizar `src/components/__tests__/__golden__/series-tokens.json` para que solo tenga la clave `"dark"` (quitar `"light"`), coherente con el test ajustado en 5.1.
- [x] 5.3 En `src/styles.css`, borrar el bloque `:root[data-theme="light"] { ... }` completo y las reglas `.logo-light { display: none; }`, `:root[data-theme="light"] .logo-dark { display: none; }` y `:root[data-theme="light"] .logo-light { display: block; }` (la última ya no aplica tras la tarea 4.1, y `.logo-light` deja de existir como clase). Verificar que `npx vitest run src/components/__tests__/styles-grafito.test.ts` pasa. También se retiraron `.theme-card`/`.theme-preview`/`.theme-split`/`.theme-label` (CSS muerto tras quitar la pestaña Tema en 3.3, fuera del texto original de esta tarea pero mismo alcance).

## 6. Traducciones y textos

- [x] 6.1 En `src/lib/i18n.ts`, quitar de los diccionarios `en`, `pt` y `fr` las claves exclusivas del tema: `Tema`, `Claro`, `Oscuro`, `'"Sistema" sigue el modo claro u oscuro de tu escritorio.'` y `"Cómo se ve AgentBoard: claro, oscuro o siguiendo tu escritorio."` (mantener la clave `Sistema`, reutilizada por el selector de idioma).
- [x] 6.2 Renombrar la clave `"Tema, idioma y exportar"` a `"Idioma, datos y exportar"` en `src/components/CommandPalette.tsx` y en los tres diccionarios de `src/lib/i18n.ts` (en/pt/fr), con su traducción correspondiente en cada idioma. Verificar con `npx vitest run` que ningún test rompe por la clave renombrada.

## 7. Verificación final

- [x] 7.1 Ejecutar `npx vitest run` (suite completa) y `cargo test --manifest-path src-tauri/Cargo.toml` y confirmar que todo pasa.
- [x] 7.2 Ejecutar `npm run build` (tsc + vite) y confirmar que compila sin errores ni referencias sueltas a `theme`/`Theme`/modo claro (`grep -ri "data-theme\|logo-light\|storedTheme\|applyTheme" src` solo debe encontrar, como mucho, comentarios o nada).
- [x] 7.3 Repasar visualmente Ajustes (pestañas Idioma/Datos/Exportar) y el panel lateral (logo, borde degradado, acento del elemento activo) para confirmar que se ven igual que antes salvo por la pestaña Tema ausente.

## Workflow follow-up

- Archivar el cambio con `openspec archive 2026-12-04-quitar-tema-claro` una vez mergeado, siguiendo el mismo patrón de commits (`test(...)`, `feat(...)`, `docs(openspec): archivar ...`) usado en los cambios anteriores de este repo.
