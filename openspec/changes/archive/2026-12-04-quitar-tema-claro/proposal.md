# Proposal

## Why

AgentBoard nació como un dashboard de un solo tema (Grafito oscuro) y el selector «Sistema / Claro / Oscuro» quedó como una opción a medias: el modo claro nunca tuvo el mismo nivel de pulido ni pruebas visuales que el oscuro, y mantenerlo duplica cada token de color, cada test de contraste y la miniatura de vista previa de Ajustes. Se decide fijar la app en un único tema (Grafito oscuro) y quitar por completo la posibilidad de tener modo claro, para simplificar la superficie de diseño y de pruebas.

## What Changes

- **BREAKING**: se elimina la preferencia de tema. La app ya no sigue el modo claro/oscuro del sistema operativo ni ofrece elegirlo: siempre se ve en Grafito oscuro.
- Se quita la pestaña «Tema» completa del diálogo de Ajustes (las miniaturas Sistema/Claro/Oscuro y su previsualización).
- Se elimina el campo `theme` de las preferencias guardadas (frontend y backend); un `settings.json` existente con un `theme` antiguo se sigue leyendo sin error, pero el valor se ignora.
- Se quita el logo claro del panel lateral (solo queda el logo oscuro) y sus dos imágenes dejan de usarse.
- Se retiran del CSS todos los tokens y reglas específicos del modo claro (`:root[data-theme="light"]`), dejando una única paleta de colores.
- Se simplifican las traducciones y la spec de interfaz para no mencionar ya un «modo claro» ni un selector de tema.

## Capabilities

### New Capabilities

(ninguna)

### Modified Capabilities

- `interfaz`: se retira todo lo que depende de tener dos modos (claro/oscuro): el logo que cambia según el tema, la paleta y los tokens de color en modo claro, el contraste del texto atenuado en modo claro, el color de arranque del borde de tarjeta como "token de tema" (pasa a ser un valor fijo), la miniatura de tema de Ajustes, y la mención a "tema claro" en el escenario del acento del elemento activo del panel lateral. Como el validador de OpenSpec no permite que un `MODIFIED` elimine un escenario existente, los seis requirements afectados se retiran con `REMOVED` y se vuelven a dar de alta con `ADDED` bajo un nombre ligeramente distinto (p. ej. «Panel lateral agrupado» → «Agrupación del panel lateral»); ver design.md.

## Impact

- **Frontend**: `src/components/SettingsDialog.tsx` (quita la pestaña Tema), `src/lib/theme.ts` (se elimina), `src/lib/api.ts` (tipo `Theme` y campo `Settings.theme`), `src/App.tsx`, `src/lib/cache.ts`, `src/dev/mock.ts`, `src/components/Sidebar.tsx` (logo claro), `src/lib/i18n.ts` (claves de traducción del tema), `src/components/CommandPalette.tsx` (texto de la pista de Ajustes), `src/styles.css` (bloque de modo claro).
- **Assets**: `src/assets/brand-light-132.png` y `brand-light-264.png` quedan sin uso y se borran.
- **Backend**: `src-tauri/src/settings.rs` (campo `theme` y su validación).
- **Tests**: `src/components/__tests__/SettingsDialog.test.tsx` (se borra, solo testeaba la miniatura de tema), `src/components/__tests__/styles-grafito.test.ts` y su golden `series-tokens.json` (se retira la parte de modo claro), `src/lib/__tests__/cache.test.ts`.
- **Specs**: `openspec/specs/interfaz/spec.md` vía el delta de este cambio.
