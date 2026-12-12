# Proposal

## Why

La interfaz actual (estética «Grafito» de esquinas rectas, apartados `By …` en inglés, filtros y ajustes en diálogos) se ha rediseñado por completo: tema oscuro único con un acento elegible, navegación agrupada en castellano, filtros en la barra superior, estados obligatorios homogéneos y dos piezas nuevas (sección Git y panel de perfil de GitHub). Mantener la interfaz vieja y parchearla costaría más que sustituirla; los datos ya los da el backend existente.

## What Changes

- **BREAKING (UI)** Se elimina el frontend actual: `src/App.tsx`, `src/styles.css`, todo `src/components/` y `src/views/` (con sus tests y goldens) y `src/lib/sections.ts`. Se reescriben con el nuevo diseño. Se conservan y adaptan `src/lib/api.ts`, `src/lib/query.ts`, `src/lib/i18n.ts`, `src/dev/mock.ts` y los módulos de lógica de `src/lib/`.
- Sistema visual por variables CSS (base fija, categóricas, semánticas, tipografía Geist/Geist Mono local, espaciado, radios, sombras) y acento elegible (9 preajustes + HEX libre, ajuste automático a contraste AA, derivados por `color-mix`), guardado en `settings.json` y aplicado en vivo.
- Shell nuevo: barra lateral agrupada y plegable (Coste · Trabajo · Herramientas · Configuración; desaparece «By Project»), barra superior con periodo, rango personalizado, agentes, proyectos, buscar, estado y ajustes; paleta de comandos; aviso de versión discreto en la barra lateral.
- Pantallas nuevas con datos reales: Resumen (KPI 3×2, gasto en el tiempo, Hoy en vivo, presupuesto, top proyectos, repartos, insights y panel de GitHub), Gasto diario, Por agente, Por modelo, Proyectos (listado, detalle de proyecto y de sesión), Por actividad, Git, Herramientas, Comandos de shell, Skills y subagentes, Servidores MCP, Tipos de agente, Precios (solo lectura) y Ajustes (pantalla, no diálogo).
- Estados obligatorios en todas las pantallas: primer arranque, cargando (skeleton), sin datos, error dentro de la tarjeta, cifras parciales y presupuesto superado.
- Ventana de la bandeja rediseñada a 360×480.
- i18n completa en es/en/pt/fr de todos los textos nuevos; se eliminan las claves sin uso.
- Se quita el interruptor «Comparar con periodo anterior»: la variación se muestra siempre que el periodo tiene anterior. Se quitan de la UI: exportar CSV/JSON, presupuestos por proyecto/agente, aviso al 100 % y bandeja con gasto de hoy (los valores guardados se conservan y el backend no cambia).
- Backend mínimo que la UI necesita: campos `accent`, `githubUser` y `githubToken` en ajustes (compatibles con archivos antiguos, token oculto en `Debug`); comando `get_insights`; `kind` (`skill`/`subagent`) y sesiones en el desglose de skills; comandos `get_git_overview` y `get_github_profile` con su contrato definitivo como stubs que devuelven el estado vacío (los backends reales llegan en cambios posteriores sin tocar la UI).

## Capabilities

### New Capabilities
- `coste-git`: pantalla Git (coste en IA por rama y por commit), su contrato `get_git_overview` y sus estados.
- `perfil-github`: panel de perfil y calendario de contribuciones de GitHub en el Resumen, cuenta de GitHub en ajustes y contrato `get_github_profile`.
- `ventana-bandeja`: ventana emergente de la bandeja con el gasto de hoy.

### Modified Capabilities
- `interfaz`: sustituye la estética Grafito y la organización de la ventana por el nuevo sistema visual, acento elegible, shell, paleta de comandos, Resumen y estados obligatorios.
- `dashboard`: sustituye Daily Activity, By Project y By Model por las pantallas Gasto diario, Por agente y Por modelo, y añade las pantallas de actividad, herramientas, shell, skills/subagentes, MCP, tipos de agente e insights.
- `proyectos`: nuevas pantallas de listado y detalle de proyecto.
- `sesiones`: el listado global de sesiones deja de tener pantalla; nueva pantalla de detalle de sesión.
- `comparacion-periodos`: la comparación deja de ser opcional; desaparecen la línea del periodo anterior y la variación por proyecto.
- `filtros`: filtros en la barra superior y rango personalizado.
- `precios-modelos`: pantalla Precios de solo lectura con origen del catálogo, actualización, modelos sin usar y presupuestos.
- `ajustes`: Ajustes como pantalla, color de acento, cuenta de GitHub y presupuestos simplificados en la UI.

## Impact

- Código: `src/` casi entero (borrado y reescritura), `src/main.tsx` (fuentes), `index.html` si referencia estilos; `src-tauri/src/settings.rs`, `commands.rs`, `lib.rs` (registro de comandos y tamaño de la bandeja), `insights.rs`, `queries.rs` (`BreakdownRow.kind`), nuevos `src-tauri/src/git.rs` y `src-tauri/src/github.rs`; `src-tauri/tauri.conf.json` (tamaño mínimo 1024×700).
- APIs Tauri: nuevos `get_insights`, `get_git_overview`, `get_github_profile`; `get_settings`/`set_settings` con tres campos nuevos; `get_breakdown(skill)` con `kind` y `sessions`. Ningún comando existente cambia de nombre ni de argumentos. El servidor MCP sigue funcionando (cambios aditivos).
- Dependencias: se sustituyen `@fontsource/sora`, `@fontsource/ibm-plex-sans` e `@fontsource/ibm-plex-mono` por `@fontsource/geist-sans` y `@fontsource/geist-mono`. Sin librerías de gráficos (SVG propio). `src-tauri/Cargo.toml` no cambia.
- Configuración: `settings.json` gana `accent`, `githubUser`, `githubToken`; los archivos antiguos se siguen leyendo.
