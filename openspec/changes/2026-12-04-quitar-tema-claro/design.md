# Design

## Context

El tema (claro/oscuro/sistema) hoy atraviesa frontend y backend: tipo `Theme` y campo `Settings.theme` en `src/lib/api.ts`, aplicación del tema en `src/lib/theme.ts` (vía `document.documentElement.dataset.theme` + `matchMedia`), la pestaña «Tema» de `SettingsDialog.tsx`, el logo que se alterna en `Sidebar.tsx`, el bloque `:root[data-theme="light"]` de `src/styles.css`, y el campo `theme: String` persistido y validado en `src-tauri/src/settings.rs`. Ver proposal.md - Why.

## Goals / Non-Goals

**Goals:**
- Quitar toda forma de llegar a un modo claro (ni manual ni siguiendo el sistema operativo).
- Dejar el código sin ramas muertas de "modo claro" (sin flags, sin CSS, sin tests parametrizados por tema).
- No romper la lectura de un `settings.json` escrito por una versión anterior que todavía tenga `"theme": "..."`.

**Non-Goals:**
- No se toca el tema nativo de la ventana de Tauri (barra de título del SO), que ya es independiente del contenido web y no se configura en este proyecto.
- No se migra ni reescribe el `settings.json` existente del usuario; simplemente se deja de leer/escribir ese campo.

## Decisions

- **Backward-compat por omisión, no por migración.** Serde ignora por defecto los campos desconocidos de un struct (no hay `#[serde(deny_unknown_fields)]` en `Settings`), así que quitar el campo `theme` del struct de Rust es suficiente: un `settings.json` viejo con `"theme":"light"` se sigue deserializando sin error, y el campo simplemente desaparece la próxima vez que se guarde. No hace falta escribir un paso de migración.
- **`:root` sigue siendo la única fuente de verdad del color.** Como `:root` en `styles.css` ya es la paleta oscura (no depende de ningún atributo), basta con borrar el bloque `:root[data-theme="light"]` y las reglas que alternan `.logo-light`/`.logo-dark`; no hace falta tocar el resto del CSS.
- **`src/lib/theme.ts` se borra entero en vez de dejarlo como no-op.** Nada más lo importa salvo `App.tsx`; mantenerlo como código muerto solo para "por si acaso" contradice la convención del repo de no dejar abstracciones sin uso.
- **Se renombra el helper `default_theme()` de `settings.rs`.** Hoy ese nombre es engañoso: se reutiliza como valor por defecto de `language`, no de `theme`. Al quitar el campo `theme`, se renombra a `default_system()` para que el nombre siga describiendo lo que hace.
- **Los assets `brand-light-*.png` se borran**, no se dejan sin referenciar: ya no los usa nada tras quitar el `<img className="logo-light">` de `Sidebar.tsx`.
- **La spec de `interfaz` se edita con REMOVED+ADDED, no con MODIFIED, para los requirements que pierden un escenario entero.** `openspec validate` rechaza un `MODIFIED` que omita un `#### Scenario:` que la spec actual todavía tiene (archivarlo "perdería" ese escenario sin dejar rastro) y, por otro lado, no permite que el mismo nombre de requirement aparezca a la vez en `ADDED` y en `REMOVED`. Para los seis requirements que pierden un escenario específico de modo claro (Panel lateral agrupado, Paleta Grafito, Texto atenuado legible, Color de arranque del borde de tarjeta, Elementos de interfaz rectos, Acento del elemento activo del panel lateral) se usa por tanto `REMOVED` sobre el nombre actual (con **Reason**/**Migration**) y se vuelve a dar de alta el contenido recortado con `ADDED` bajo un nombre ligeramente reformulado (p. ej. «Paleta Grafito» → «Paleta de color Grafito»). El único requirement que no pierde ningún nombre de escenario (`Colores de gráficos intactos`, solo cambia el texto de «Gasto diario por agente») sí se queda como `MODIFIED` normal.

## Risks / Trade-offs

- [Alguien tenía el tema claro activo y lo echa de menos] → Es justo el objetivo del cambio (decisión explícita del usuario); no se ofrece alternativa porque no debe quedar forma de volver a un modo claro.
- [Un test o golden file queda huérfano referenciando "light" y da una falsa sensación de cobertura] → Las tareas incluyen borrar/editar cada archivo de test y el golden `series-tokens.json` en el mismo cambio, no después.
