# Tasks

Reglas para todo el cambio (no son tareas):
- TDD estricto en cada grupo: **rojo** (test que falla por la razón esperada) → **verde** (mínimo código) → **refactor** (SRP, nombres claros, regla del boy scout). Ningún código de producción sin un test fallando antes.
- Diseño de tests: particiones de equivalencia, valores límite, golden solo para salidas textuales estables, error guessing. Dobles: fakes primero (invoke falso, reloj falso, `localStorage` en memoria), después stubs/mocks, después spies. Tests ligeros; una suite que se cuelga se corta.
- Mutation testing solo sobre el diff de cada grupo (Stryker en TS, `cargo mutants --in-diff` en Rust): > 95 % o justificar supervivientes; abortar si supera 3 minutos.
- Antes de cada commit: `cargo fmt` dentro de `src-tauri/`; deben pasar `cargo test --workspace`, `cargo clippy --all-targets --workspace` (desde `src-tauri/`), `npx vitest run`, `npx tsc -b` y `npm run build`.
- Commits pequeños en Conventional Commits en español (`feat(ui): …`, `test(ajustes): …`, `refactor(ui): …`), asunto < 72 caracteres, sin punto final. Sin push ni PR.
- No se commitean carpetas ignoradas por git ni `.claude/`, `.serena/`, `.mcp.json`, `apm.*` o `.gitignore`; `src-tauri/Cargo.toml` no cambia en este cambio.

## 1. Ajustes: acento y cuenta de GitHub (Rust)

- [x] 1.1 Rojo: tests en `settings.rs` — archivo antiguo sin `accent`/`githubUser`/`githubToken` se lee con `#f2a33a`/`None`/`None`; roundtrip guarda los tres campos; verificar que fallan con `cargo test settings`
- [x] 1.2 Verde: añadir `accent`, `github_user`, `github_token` con sus valores por defecto; verificar `cargo test settings` en verde
- [x] 1.3 Rojo: tests de `validate()` — acento `#f2a33a` ok, `#F2A33A` ok, `#f2a33` / `f2a33a` / `#gggggg` → «color de acento no válido»; usuario `a`, 39 caracteres, `a-b` ok; vacío → `None`; `-a`, `a-`, `a--b`, 40 caracteres, `a_b` → «usuario de GitHub no válido»; token con espacio rechazado, vacío → `None`
- [x] 1.4 Verde: implementar validación y normalización sin crates nuevos; verificar tests del 1.3 en verde
- [x] 1.5 Rojo→verde: `Debug` de `Settings` muestra `github_token: "***"` y nunca el valor; verificar con test que formatea `{:?}`
- [x] 1.6 Refactor y mutantes sobre el diff de `settings.rs`; `cargo fmt`, `cargo clippy --all-targets --workspace`; commit `feat(ajustes): acento y cuenta de GitHub en los ajustes`

## 2. Backend aditivo para la interfaz (Rust)

- [x] 2.1 Rojo: test de `skills_and_agents` con una skill `pdf` (3 usos en 2 sesiones) y un subagente `Explore`: filas con `kind` `skill`/`subagent`, `sessions` 2 y misma `key`/`label` que antes; misma etiqueta usada como skill y como subagente da dos filas
- [x] 2.2 Verde: `BreakdownRow.kind: Option<String>` (omitido si `None`) y consulta agrupada por tipo con `COUNT(DISTINCT session_id)`; verificar tests de `insights` y `queries` y que los tests del servidor MCP siguen en verde
- [x] 2.3 Rojo→verde: comando `get_insights({ filter, tz })` que devuelve `findings::compute` con el reloj del sistema; test de la función envoltorio con base en memoria comparando con `compute` directo (mismo orden)
- [x] 2.4 Rojo→verde: `src-tauri/src/git.rs` con los tipos `GitOverview`/`GitBranchRow`/`GitCommitRow`/`GitDay` (serde camelCase) y `get_git_overview` stub; test que serializa el overview vacío con los nombres de campo exactos del contrato
- [x] 2.5 Rojo→verde: `src-tauri/src/github.rs` con `GithubProfile`/`ContributionDay` (serde camelCase) y `get_github_profile({ force })` stub que devuelve `None`; test de serialización del contrato y del stub
- [x] 2.6 Registrar `get_insights`, `get_git_overview` y `get_github_profile` en `generate_handler!`; ventana `panel` a `inner_size(360.0, 480.0)`; `tauri.conf.json` ventana `main` con `minWidth 1024` y `minHeight 700`; verificar `cargo build` y `cargo test --workspace`
- [x] 2.7 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commits `feat(insights): …`, `feat(git): contrato del resumen de Git`, `feat(github): contrato del perfil de GitHub`, `chore(ventanas): tamaños de la ventana principal y la bandeja`

## 3. Contratos y datos de desarrollo (TS)

- [x] 3.1 Rojo: tests de `api.ts` con `invoke` falso — `gitOverview`, `githubProfile(force)`, `insights` llaman al comando y argumentos exactos (`get_git_overview {filter,tz}`, `get_github_profile {force}`, `get_insights {filter,tz}`)
- [x] 3.2 Verde: tipos de D10 del diseño en `api.ts`, `Settings` con `accent`, `githubUser`, `githubToken`, `BreakdownRow.kind`; verificar `npx tsc -b` y `npx vitest run src/lib`
- [x] 3.3 Rojo→verde: `src/dev/mock.ts` responde a los tres comandos nuevos (un `GitOverview` no vacío con ramas en los tres estados y un commit «sin sesiones», un `GithubProfile` con 371 días, insights de las cuatro severidades) y a `get_settings` con los campos nuevos; test que invoca cada comando con los mocks instalados
- [x] 3.4 Commit `feat(api): contratos de Git, GitHub e insights`

## 4. Lógica pura de presentación (TS)

- [x] 4.1 Rojo→verde→refactor: `src/lib/accent.ts` — `accentSet` (por defecto con entrada inválida, `#RGB`, sin ajuste para `#f2a33a`, ajuste para `#3b4bd8` con ratio ≥ 4.5, tope de 30 pasos con `#000000`, `ink` negro/blanco), `PRESETS` en orden
- [x] 4.2 Rojo→verde→refactor: `src/lib/theme.ts` — `applyAccent` escribe `--accent`/`--accent-ink` en un root falso y en `localStorage` falso; `initialAccent(storage)` ignora valores inválidos
- [x] 4.3 Rojo→verde→refactor: `src/lib/debounce.ts` con reloj falso (un único guardado 300 ms después del último cambio)
- [x] 4.4 Rojo→verde→refactor: `src/lib/period.ts` gana `custom` (`from` = inicio local de Desde, `to` = inicio del día siguiente a Hasta; inválido si Desde > Hasta) y `previousRange` nulo para `custom`; `filterStore` sin `compare` (la clave antigua se ignora) y `prevFilter` siempre que haya anterior; ajustar sus tests existentes
- [x] 4.5 Rojo→verde→refactor: `src/lib/nav.ts` — grupos y orden exactos, «Nuevo» solo en Git, sin «By Project», persistencia de pantalla con storage falso (valor desconocido → Resumen)
- [x] 4.6 Rojo→verde→refactor: `src/lib/agents.ts` — monograma y color por id (CC, CX, CP, GM, OC, CR; color de marca `--agent-*`; desconocido → 2 letras en mayúscula y `--agent-unknown` (= `--cat-7`)) y orden de apilado
- [x] 4.7 Rojo→verde→refactor: `src/lib/chart.ts` — `niceMax`, `barGap` (40/41, 100/101), `heatLevel` (0, 0.19, 0.2, 0.44, 0.45, 0.69, 0.7, 1), `contribLevel` (0, 1, 3, 4, 6, 7, 10, 11), `movingAverage7`
- [x] 4.8 Rojo→verde→refactor: `src/lib/calendar.ts` — semanas lunes–domingo con la semana actual al final (26 y 53), meses en el cambio de mes, etiquetas de día por idioma, días futuros vacíos; `src/lib/identicon.ts` determinista, simétrico y distinto para `octocat`/`OCTOCAT` iguales (minúsculas)
- [x] 4.9 Rojo→verde→refactor: `src/lib/palette.ts` — búsqueda sin mayúsculas ni acentos («7 dias» encuentra «7 días»), 8 resultados por grupo, orden de grupos, navegación ↑↓ con límites
- [x] 4.10 Rojo→verde→refactor: `src/lib/today.ts` (mover `ACTIVE_MS`, `todayRanges`, `lastUsedSession` y sus tests desde la vista actual) y `src/lib/insights.ts` (texto y acción por `kind`, respaldo a `message`)
- [x] 4.11 Rojo→verde→refactor: `src/lib/format.ts` — dinero `$1,234.50` en los cuatro idiomas, recuentos con coma, tokens `9.2 M`/`141 k`, fecha relativa de commit («hoy 20:41», «ayer 17:20», «11 dic 12:30») con reloj falso
- [x] 4.12 Mutantes sobre el diff de `src/lib/`; commits por módulo (`feat(ui): cálculo del acento con contraste AA`, …)

## 5. Sistema visual y componentes comunes

- [x] 5.1 Sustituir fuentes: `@fontsource/geist-sans` y `@fontsource/geist-mono` (400/500/600) en `package.json` y `main.tsx`, quitar Sora e IBM Plex; verificar `npm run build` sin referencias a las fuentes antiguas
- [x] 5.2 Rojo→verde: `src/styles/tokens.css` con el bloque `:root` de D1 y `app.css`; test que lee `tokens.css` y comprueba cada variable y valor de D1 (golden de texto)
- [x] 5.3 Rojo→verde→refactor: `Card` con estados (skeleton, vacío, error con «Reintentar» que invalida solo su consulta, contenido) usando `QuerySnapshot` falsos
- [x] 5.4 Rojo→verde→refactor: `Kpi` (valor destacado/normal, variación con color según dirección favorable, asterisco), `Monogram`, `Chip`, `Button` (primario/secundario/fantasma/peligro), `Segmented`, `Switch`, `Dialog` (Escape y foco atrapado)
- [x] 5.5 Rojo→verde→refactor: `DataTable` (orden por columna, paginación de 25 «{a}–{b} de {n}», virtualización > 200 filas reutilizando `virtual.ts`, contenedor con scroll horizontal, fila de totales, filas desplegables)
- [x] 5.6 Rojo→verde→refactor: gráficos de `src/components/charts/` — `StackedBars` (orden de apilado, hover que atenúa al 55 %, tooltip con total, clic por barra), `AreaLine`, `DualAxis`, `Donut` (top 4 + Resto), `HBars`, `Heatmap`, `ContributionCalendar` (teclado y `aria-live`), `ProgressBar`; cada uno con `role="img"` y `aria-label`, sin transiciones de geometría
- [x] 5.7 Rojo→verde: `PartialNotice` (texto con llamadas y modelos, enlace a Precios) y `FirstRun`
- [x] 5.8 Mutantes sobre el diff; commits por componente

## 6. Shell de la aplicación

- [x] 6.1 Rojo→verde→refactor: `Sidebar` — grupos/entradas/orden, activo, plegado persistente, pie «Local · {n} archivos», aviso de versión con «Actualizar y reiniciar»/«Más tarde»/progreso y punto sobre Ajustes con la barra plegada (updater falso)
- [x] 6.2 Rojo→verde→refactor: `Topbar` — selector de periodo (etiquetas cortas, `title`/`aria-label`), popover de rango personalizado (deshabilitado si inválido), filtros de agentes y proyectos (resumen, puntos, buscar, «Seleccionar todos»), botón Buscar, estado «Actualizado hace…/Actualizando…» con `queryStore` falso, botón Ajustes
- [x] 6.3 Rojo→verde→refactor: `CommandPalette` — Ctrl/⌘K global, grupos, Intro abre pantalla/periodo/proyecto/sesión, Escape cierra, «Sin resultados…»
- [x] 6.4 Rojo→verde→refactor: nueva `App` (`src/app/App.tsx`) — pantalla activa y detalles, migas, `React.lazy` por pantalla, acento inicial desde storage y después desde ajustes, primer arranque hasta `ingest://done`; `main.tsx` apunta a la nueva `App` manteniendo mocks, `?panel=1`, `?probe=1`, `?perf=1`
- [x] 6.5 Mutantes sobre el diff; commits `feat(ui): barra lateral`, `feat(ui): barra superior y filtros`, `feat(ui): paleta de comandos`, `feat(ui): nueva estructura de la app`

## 7. Pantallas de Coste

- [x] 7.1 Rojo→verde→refactor: Resumen — KPI 3×2, gasto en el tiempo (hora con Hoy), «Hoy en vivo» (sesión activa < 15 min, sin peticiones con ventana oculta), presupuesto (normal, superado, sin presupuesto), top proyectos (clic abre detalle), repartos, insights (vacío y acciones), aviso parcial y estado «Todavía no hay actividad hoy» con «Ver los últimos 7 días»; tests con `invoke` falso
- [x] 7.2 Rojo→verde→refactor: Gasto diario — apilar por agente/modelo, KPI (mediana, día más caro, días sobre presupuesto o «—»), media móvil, línea de presupuesto, filtro por día al pulsar barra y su eliminación, tabla
- [x] 7.3 Rojo→verde→refactor: Por agente — reparto, tarjetas, «Excluido por el filtro de agentes» + «Incluir», comparativa con modelos por agente y totales
- [x] 7.4 Rojo→verde→refactor: Por modelo — donut «{total} con precio», edición/acierto («sin datos suficientes»), ranking con «Sin precio» y «Local · gratis»
- [x] 7.5 Mutantes sobre el diff; un commit por pantalla

## 8. Pantallas de Trabajo

- [x] 8.1 Rojo→verde→refactor: Proyectos — columnas, totales, búsqueda con «Ningún proyecto coincide con «{q}».», orden por defecto coste desc, clic abre detalle
- [x] 8.2 Rojo→verde→refactor: Detalle de proyecto — cabecera, KPI ×6, gasto diario, repartos por actividad/modelo/rama, herramientas con tasa > 10 % resaltada, sesiones paginadas con orden en servidor (`list_sessions` con `projectKey` y `SessionSort`)
- [x] 8.3 Rojo→verde→refactor: Detalle de sesión — ficha, etiqueta principal/subagente con enlace a la padre, coste acumulado con marcas de compactación, turnos paginados con errores en rojo, subagentes solo si existen
- [x] 8.4 Rojo→verde→refactor: Por actividad — tabla y heatmap por día o semana (Todo o > 90 días) con niveles de D8
- [x] 8.5 Rojo→verde→refactor: Git — KPI con nulos «—», doble eje, ramas con chips de estado, últimos commits con fecha relativa y «sin sesiones», estados vacío («Ampliar a 90 días», oculto con 90 d/Todo), sin git y repos omitidos; tests con overviews falsos (incluido el vacío del stub)
- [x] 8.6 Mutantes sobre el diff; un commit por pantalla

## 9. Pantallas de Herramientas

- [x] 9.1 Rojo→verde→refactor: Herramientas — KPI ×4, agentes por herramienta (consultas por agente), tasa > 10 % en color de error, barra correctas/errores
- [x] 9.2 Rojo→verde→refactor: Comandos de shell — búsqueda y mensaje sin coincidencias, nota del coste asociado
- [x] 9.3 Rojo→verde→refactor: Skills y subagentes — separación por `kind`, KPI con porcentajes del gasto, tablas ordenadas por invocaciones
- [x] 9.4 Rojo→verde→refactor: Servidores MCP — KPI (sobrecarga media, coste o «—»), tabla expandible con herramientas `mcp__{servidor}__…`, nota
- [x] 9.5 Rojo→verde→refactor: Tipos de agente — KPI, barra principal gris + tramos por tipo, «Sin subagentes en el periodo», desglose
- [x] 9.6 Mutantes sobre el diff; un commit por pantalla

## 10. Configuración, GitHub y bandeja

- [x] 10.1 Rojo→verde→refactor: Precios — chip de catálogo con fecha, «Actualizar precios» (giro, invalidación al terminar, aviso de fallo con «Reintentar»), nota de solo lectura, «Requiere atención» primero, grupos Claude/GPT/OpenCode/Otros plegables (plegados sin llamadas), «Mostrar modelos sin usar», etiquetas de origen, presupuestos mensual y diario
- [x] 10.2 Rojo→verde→refactor: Ajustes › Apariencia — presets, HEX válido/inválido, nota AA, «Restablecer», derivados y vista previa; aplica al instante y guarda con debounce conservando el resto de ajustes
- [x] 10.3 Rojo→verde→refactor: Ajustes › General, Datos y privacidad (solo memoria, carpetas detectadas, diálogo de reconstruir), Presupuesto (validación bajo el campo, aviso al 80 %), Acerca de (versión y actualizador); guardar conserva `budgets`, `alertAt100`, `trayShowsToday`
- [x] 10.4 Rojo→verde→refactor: Ajustes › Cuenta de GitHub — validación de usuario, token enmascarado, «Conectado como @{usuario}», «Desconectar» borra ambos
- [x] 10.5 Rojo→verde→refactor: panel de GitHub — identicon, identidad y estadísticas, rachas, calendario 26 semanas y popover «Año» (×, «6 meses», Escape), disposición ≥ 1280 / < 1280, estados sin cuenta (incluido `null` del stub con usuario guardado), cargando, `stale`, y errores `offline`/`not_found`/`unauthorized`/`rate_limited`
- [x] 10.6 Rojo→verde→refactor: ventana de la bandeja — contenido de la spec, bloques ocultos sin datos/sin presupuesto, «(sin proyecto)», idioma y acento de los ajustes, refresco con `data:changed`/`panel://shown`, «Abrir AgentBoard» llama a `show_main`
- [x] 10.7 Mutantes sobre el diff; un commit por pantalla

## 11. i18n y retirada del frontend antiguo

- [x] 11.1 Rojo: test que extrae los literales de `t("…")` de `src/**/*.tsx` y falla si falta traducción en `en`, `pt` o `fr`; verificar que falla con las claves nuevas
- [x] 11.2 Verde: añadir traducciones en/pt/fr de todas las claves nuevas (incluidos los ejemplos en inglés de D14) y borrar las claves sin uso; verificar test del 11.1 y que el Resumen en inglés muestra «Overview» / «Everything at a glance»
- [x] 11.3 Borrar `src/App.tsx`, `src/styles.css`, `src/components/` antiguos (con `__tests__` y `__golden__`), `src/views/` (con `__tests__`, `__golden__`, `fixture.ts`) y `src/lib/sections.ts`; verificar que no queda ninguna importación a ellos (`npx tsc -b`) y que `npx vitest run` pasa
- [x] 11.4 Adaptar `src/dev/perfHarness.ts` y `perfStats.ts` a la nueva `App`; verificar su test
- [x] 11.5 Commits `feat(i18n): textos del nuevo diseño en cuatro idiomas` y `refactor(ui): retirar el frontend anterior`

## 12. Verificación de integración

- [x] 12.1 Ejecutar `cargo fmt --check`, `cargo test --workspace`, `cargo clippy --all-targets --workspace`, `npx vitest run`, `npx tsc -b` y `npm run build`; todo en verde
- [x] 12.2 Comparar el JS total de `dist/assets/*.js` con el build anterior al cambio; verificar crecimiento ≤ 15 %
- [x] 12.3 Con `npm run dev` y los mocks, recorrer las 15 pantallas, detalles, paleta, bandeja (`?panel=1`) y los cuatro idiomas a 1024, 1280 y 1440 px de ancho; verificar sin desbordes con `?probe=1` y que el acento cambia en vivo
- [x] 12.4 `openspec validate nuevo-frontend --strict` en verde
