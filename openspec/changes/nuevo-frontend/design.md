# Design

## Context

- Frontend actual: React 19 + Vite + TypeScript, sin router ni librería de gráficos (gráficos SVG propios en `src/components/Charts.tsx`), estilos en un único `src/styles.css`, fuentes Sora/IBM Plex vía `@fontsource`. Datos por `invoke` de Tauri a través de `src/lib/api.ts`, cacheados en `src/lib/query.ts` (`useQuery`, invalidación por generación en `data:changed`), filtros en `src/lib/filterStore.ts` (guarda ocultos y `compare`), Resumen en una sola petición (`get_dashboard_snapshot` vía `src/lib/useData.ts`).
- Ventana de bandeja: la misma app con `?panel=1` (`src/main.tsx`), creada en `src-tauri/src/lib.rs` con `inner_size(360.0, 500.0)`.
- Backend: `settings.rs` (serde `camelCase` + `default`, sin `deny_unknown_fields`), `findings::compute(conn, f, now, tz)` solo expuesto por el servidor MCP, `insights::skills_and_agents` mezcla skills y subagentes sin sesiones.
- Motivación y alcance: ver proposal.md. Comportamiento: ver specs del cambio.

## Goals / Non-Goals

**Goals:**
- Reescritura completa de la capa de presentación con un sistema de tokens CSS único y componentes pequeños y testeables.
- Lógica de presentación (acento, formato, calendario, heatmap, paleta, tablas derivadas) en funciones puras de `src/lib/` con tests, separadas de los componentes.
- Contratos de Git y GitHub fijados ahora para que sus backends lleguen después sin tocar la UI.

**Non-Goals:**
- Router, gestor de estado global nuevo, librería de componentes o de gráficos.
- Cambiar el modelo de datos, la ingesta, los precios o el servidor MCP más allá de los cambios aditivos listados.
- Implementar la lectura de repos git o las peticiones a GitHub.

## Decisions

### D1. Tokens CSS como única fuente de estilo
`src/styles/tokens.css` define exactamente:
```css
:root {
  --bg:#0f0f10; --surface-1:#161618; --surface-2:#1c1c1f; --surface-3:#232326;
  --border:#262629; --border-strong:#2e2e32;
  --text-primary:#ededee; --text-secondary:#b4b4b8; --text-label:#9a9a9f; --text-muted:#848489; --text-faint:#5d5d63;
  --neutral-strong:#3a3a3f; --chart-neutral:#4a4a50; --scrim:rgb(8 8 9 / 0.62);
  --accent:#f2a33a; --accent-ink:#0f0f10;
  --card-edge:var(--accent);
  --accent-soft:color-mix(in srgb, var(--accent) 16%, var(--bg));
  --accent-muted:color-mix(in srgb, var(--accent) 34%, var(--bg));
  --accent-line:color-mix(in srgb, var(--accent) 55%, var(--bg));
  --accent-area:color-mix(in srgb, var(--accent) 22%, transparent);
  --heat-0:var(--surface-2);
  --heat-1:color-mix(in srgb, var(--accent) 42%, var(--surface-2));
  --heat-2:color-mix(in srgb, var(--accent) 62%, var(--surface-2));
  --heat-3:color-mix(in srgb, var(--accent) 82%, var(--surface-2));
  --heat-4:var(--accent);
  --cat-1:#c9a3e6; --cat-2:#7cc4b4; --cat-3:#8fb0e8; --cat-4:#e6c27a; --cat-5:#e89a9a; --cat-6:#a8c97f; --cat-7:#9aa3ad; --cat-8:#d4a5c4;
  --agent-claude-code:#d97757; --agent-codex:#4c8df6; --agent-copilot:#d96bc0; --agent-gemini:#8e7cff; --agent-opencode:#c9c9cf; --agent-cursor:#9fb1c7; --agent-muse-code:#23b5d3; --agent-unknown:var(--cat-7);
  --success:#4cc38a; --warning:#e5b546; --error:#f07272; --info:#8fb0e8;
  --font-sans:"Geist Sans", "Geist", system-ui, sans-serif; --font-mono:"Geist Mono", ui-monospace, monospace;
  --fs-axis:11px; --fs-label:12px; --fs-small:12.5px; --fs-body:13px; --fs-nav:13.5px; --fs-card-title:14px;
  --fs-title:22px; --fs-kpi:24px; --fs-kpi-lg:28px; --fs-live:34px; --fs-tray:44px;
  --space-1:4px; --space-2:8px; --space-3:12px; --space-4:16px; --space-5:20px; --space-6:24px; --space-8:32px; --space-12:48px;
  --radius-xs:2px; --radius-badge:5px; --radius-chip:6px; --radius-nav:7px; --radius-control:8px; --radius-group:9px;
  --radius-card:0; --radius-popover:10px; --radius-window:12px; --radius-dialog:14px; --radius-pill:999px;
  --shadow-tooltip:0 8px 24px rgb(0 0 0 / 0.45); --shadow-popover:0 12px 32px rgb(0 0 0 / 0.5); --shadow-dialog:0 24px 64px rgb(0 0 0 / 0.6);
  --focus-ring:0 0 0 2px var(--bg), 0 0 0 4px var(--accent);
}
```
Tintes de fondo por sufijo alfa: badges categóricos `+24` (14 %), éxito `+1a`, aviso `+1f`/`+24`, error e info `+1f`. Tipografía (tamaño/peso/tracking/interlineado): tray 44/600/−0.035em/1.05; live 34/600/−0.03em; kpi-lg 28/600/−0.02em/1.15; kpi 24/600/−0.02em/1.15; title 22/600/−0.02em; card-title 14/600; nav 13.5/400; body 13/400/1.45; small 12.5/400–500/1.45; label 12/400–500; axis 11/400 en `--text-muted`. Animaciones: pulso opacidad 1→.3→1 1.8 s ease-in-out; skeleton gradiente `#1a1a1d → #222225 → #1a1a1d` (background-size 200 %) 1.4 s; giro 0.9 s linear; todas anuladas con `prefers-reduced-motion: reduce`.
`src/styles/app.css` contiene las clases de componentes. CSS plano (sin CSS-in-JS ni módulos) porque el proyecto ya lo usa y no añade dependencias. *Alternativa descartada*: CSS Modules por pantalla — más archivos y sin beneficio con un único tema.

### D2. Acento: cálculo en `src/lib/accent.ts`, aplicación en `src/lib/theme.ts`
`accentSet(hex)`: parsea `#RGB`/`#RRGGBB` (si falla, `#f2a33a`); luminancia WCAG (`v/255 ≤ 0.03928 ? v/12.92 : ((v+0.055)/1.055)^2.4`, pesos 0.2126/0.7152/0.0722); mientras `contrast(c, #0f0f10) < 4.5` y `k < 30`, `c = c + (255 − c)·0.06`, `k++`; devuelve `{ accent, raw, adjusted: k>0, ratio (1 decimal), ink }` con `ink = contrast(accent,#0f0f10) ≥ contrast(accent,#ffffff) ? "#0f0f10" : "#ffffff"`. `PRESETS = [Naranja #f2a33a, Ámbar #e8c547, Verde #57c785, Turquesa #3cc7c0, Azul #5b9cf5, Índigo #7c86f0, Violeta #a77cf0, Rosa #ec6fb0, Coral #f2735e]`.
`applyAccent(hex, root = document.documentElement, storage)` escribe `--accent`/`--accent-ink` y `localStorage["agentboard.accent"]`. Los derivados los resuelve `color-mix` (Chromium/WebView2 y WebKitGTK actuales lo soportan). *Alternativa descartada*: calcular todos los derivados en JS — duplica lógica que CSS ya hace y obliga a reescribir 12 variables por cambio.
Guardado: Ajustes aplica al instante y llama a `set_settings` con debounce de 300 ms (`src/lib/debounce.ts`, testeado con reloj falso).

### D3. Ajustes en Rust
`Settings` añade `accent: String` (default `"#f2a33a"`), `github_user: Option<String>`, `github_token: Option<String>`. `validate()` añade: acento `^#[0-9a-fA-F]{6}$` («color de acento no válido»), usuario `^[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}$` («usuario de GitHub no válido», implementado sin regex: recorrido de caracteres, sin crate nuevo), token sin espacios. Cadenas vacías se normalizan a `None` antes de validar. `Debug` manual que imprime `github_token: "***"` si hay valor. TS `Settings` añade `accent: string; githubUser: string | null; githubToken: string | null`.

### D4. Navegación sin router
`src/lib/nav.ts` define `ScreenId = "overview"|"daily"|"agent"|"model"|"projects"|"activity"|"git"|"tools"|"shell"|"skills"|"mcp"|"agentTypes"|"pricing"|"settings"` y `NAV_GROUPS` (Coste: overview, daily, agent, model · Trabajo: projects, activity, git[nuevo] · Herramientas: tools, shell, skills, mcp, agentTypes · Configuración: pricing, settings) con título, pregunta e icono (trazos SVG de 24, 1.7 px). Estado de `App`: `{ screen, projectKey?, sessionId?, settingsSection? }`, persistido en `localStorage["agentboard.screen"]` (solo `screen`). Pantallas cargadas con `React.lazy` salvo el Resumen. *Alternativa descartada*: añadir un router — dependencia y URL sin valor en una app de escritorio.

Textos de cabecera: Resumen «Todo de un vistazo»; Gasto diario «¿Cuánto gasto cada día?»; Por agente «¿Qué agente uso más?»; Por modelo «¿Uso el modelo adecuado?»; Proyectos «¿Qué proyecto se lleva el gasto y por qué?»; Por actividad «¿En qué se va el gasto?»; Git «¿Cuánto me cuesta cada rama y cada commit?»; Herramientas «¿Qué herramientas usa y dónde fallan?»; Comandos de shell «¿Qué comandos ejecuta?»; Skills y subagentes «¿Qué skills y subagentes invoco?»; Servidores MCP «¿Qué servidores MCP uso?»; Tipos de agente «¿Cuánto cuestan los subagentes de cada agente?»; Precios «¿Están bien los precios? ¿Voy dentro del presupuesto?»; Ajustes «Apariencia, datos, cuenta de GitHub y presupuesto»; detalle de sesión «¿En qué se fue el dinero de esta sesión?».

### D5. Filtros
`PeriodKind` gana `"custom"` con `{ from, to }` (epoch ms, inicio local de Desde y del día siguiente a Hasta). `previousRange` devuelve `null` para `custom` y `all`. Se elimina `compare` de `FilterState` (la clave `agentboard.compare` se ignora); `prevFilter` existe siempre que haya periodo anterior. Agentes/proyectos siguen guardándose como ocultos.

### D6. Medidas del shell y componentes (px)
| Pieza | Medidas |
| --- | --- |
| Barra lateral | 232 ancho (64 plegada) · relleno 14 10 12 · `--surface-1` · borde derecho 1 · no sticky |
| Logotipo | fila h32 · icono 22 (`--accent-soft` + `--accent`) · «AgentBoard» 15/600 |
| Grupo | separación 18 · etiqueta 12/500 mayúsculas tracking 0.07em relleno 0 10 6 |
| Elemento nav | min-h 32 · relleno 0 10 · gap 10 · radio 7 · 13.5 · icono 16 trazo 1.7 · activo `--accent-soft` + icono `--accent` · hover `--surface-2` |
| «Nuevo» | 12/500 · interlineado 16 · relleno 0 6 · píldora · borde 1 `--accent-muted` · texto `--accent` |
| Aviso de versión | relleno 10 10 10 12 · radio 9 · fondo `--bg` · botón h28 radio 6 |
| Pie | candado 13 + texto 12 · botón plegar 32×32 radio 7 |
| Barra superior | min-h 56 · relleno 10 24 · gap 6 · borde inferior 1 · una fila ≥ 1280 |
| Periodo | grupo relleno 3 gap 2 radio 9 borde 1 `--surface-1` · segmento h26 relleno 0 7 radio 6 12.5/500 · botón rango 30×26 |
| Filtros | h32 · relleno 0 10 · gap 8 · radio 8 · 12.5 · hasta 5 puntos de 10 solapados −3 con anillo 2 · chevron 14 |
| Menú de filtro | 38 bajo el botón · ancho 240/260 · relleno 6 · radio 10 · filas h34 (casilla 15, badge 18) · búsqueda h34 |
| Buscar | 150×32 · «Buscar…» + kbd 12 |
| Estado | ancho 136 · punto 7 · 12 px · gap 6 |
| Contenido | relleno 24 28 56 · ancho máx. 1680 · gap 20 |
| Cabecera | h1 22/600 · pregunta 14 `--text-label` · gap 4 · metadatos 12.5 a la derecha |
| Tarjeta | `--surface-1` · borde 1 en degradado (`--card-edge` → `--border`, 135°) · radio 0 · relleno 16 · título 14/600 + subtítulo 12 |
| Aviso parcial | relleno 8 12 · radio 8 · icono 15 `--warning` · 12.5 |
| KPI | relleno 14 16 · borde como Tarjeta · radio 0 · gap 6 · etiqueta 12 · valor 28 (Resumen) / 24 · subtítulo 12 · Resumen `repeat(3, minmax(0,1fr))` gap 12 · resto `repeat(auto-fit, minmax(200px,1fr))` |
| Tabla | cabecera 12/500 relleno 9 12 fondo `--surface-1` · celda 13 relleno 9 12 · fila 37 (50 con 2.ª línea) · paginación 28×28 radio 7 texto 12 · `min-width` 860–1320 con scroll horizontal |
| Paleta | ancho máx. 620 · 96 desde arriba · radio 14 · input h52 15 px · filas h36 |
| Diálogo | ancho máx. 440 · relleno 20 · radio 14 · botones h34 |
| Monograma | 20×20 (tablas) / 16 (filtros) / 28 (tarjetas) · radio 5 · Geist Mono 12/600 · fondo color + `24` |
| Bandeja | 360×480 · radio 12 · cabecera h44 · cifra 44 · botón h38 |
| Panel GitHub | 400 (364 útiles) · relleno 18 · gap 18 · radio 10 · sticky top 16 ≥ 1280 · avatar 64 (identicon 5×5 de 8, gap 1) · nombre 16/600 · usuario 12.5 mono · bio 12.5/1.5 · stats 3 col gap 8 mosaico relleno 10 radio 8 fondo `--bg` cifra 16/600 |
| Calendario | 26 sem × 7 · celdas 11 · gap 2 · radio 2 (336×89) · días 11 en columna de 14 · meses 11 en fila de 12 · total 356 · «Año» popover 740 (máx. 100vw−48) 40 bajo la cabecera, relleno 16, radio 10, `--surface-3` · 53 sem (687×89) · selector grupo relleno 2 borde 1 radio 7, botones h24 relleno 0 8 radio 5 12 px |

### D7. Estructura de cada pantalla
- **Resumen**: `.rs-wrap` (≥ 1280: fila gap 20, principal `flex:1 1 0`, GitHub `flex:0 0 400px` sticky; < 1280: `column-reverse`, GitHub como banda con bloques `flex:1 1 300px` y gap 18×28) → aviso parcial → KPI 3×2 (Gasto total, Ritmo de gasto y Sesiones a 28 px; Llamadas al modelo, Tokens y Acierto de caché a 24 px; todos con línea inferior `.kpi-sub` de 12 px: variación «+10.7%» con flecha y «vs {periodo}» solo en Gasto total, `signedDelta` en `lib/delta.ts`) → «Gasto en el tiempo» (h220, `StackedArea`: áreas apiladas por agente en `STACK_ORDER` con `buckets`/`stackSeries`, relleno del color de marca al 20 % y línea de 1.5 px `non-scaling-stroke` en el borde de cada banda, polilínea con los días sin gasto a 0; hover con guía vertical, puntos por banda y tooltip con cada agente y el total) → fila «Hoy en vivo» («Se actualiza mientras trabajas», píldora «En directo» con pulso y borde del acento; importe de 34 px del acento con «+{$} en el último minuto · {$}/h ahora» de 12 px, ambos con `get_summary` desde hace 1 y 60 min; minigráfico «Gasto por hora hoy» 160×48 del acento con `get_timeseries(hour)` desde las 00:00; separador, «Sesión activa» con enlace «Ver sesión», monograma 28, «{proyecto} · {rama}» y «{Agente} · {modelo}» en mono, coste y duración a la derecha; sin sesión activa no hay sección) + «Presupuesto de {mes}» («Mensual · {límite}», «Ajustar») → «Reparto por agente» a todo el ancho de la columna principal. Sin «Top proyectos», «Reparto por modelo» ni «Insights» (ver Decisiones). Datos: `get_dashboard_snapshot`, `list_prices` (llamadas sin precio), `get_github_profile`, `get_settings`.
- **Gasto diario**: segmentado «Apilar por Agente · Modelo» → aviso parcial → KPI (Total del periodo; Media diaria + «Mediana»; Día más caro; Días sobre el presupuesto diario + «Presupuesto diario: {x}») → «Coste por día» h260 (leyenda + «Media móvil 7 días» + «Presupuesto diario»; tooltip con «Media 7 días: {x} · Clic para filtrar») → tabla (Fecha+día semana, Coste, Sesiones, Llamadas, Tokens entrada, Tokens salida, Acierto caché). Datos del snapshot (`daily`, `dailyByAgent`, `dailyByModel`).
- **Por agente**: «Reparto del gasto» + total con barra segmentada (10 px, un tramo por agente, de más a menos gasto) → tarjetas por agente (`minmax(230px, 1fr)`: monograma, nombre y carpeta; coste 24 px y «{pct} del total»; minigráfico 220×40 `preserveAspectRatio="none"` con área y línea de 1.5 px del color del agente; rejilla 2×2 Llamadas, Sesiones, Acierto de caché, Errores; excluida con opacidad 0.45) → «Comparativa» con «Mismas métricas, una fila por agente» (Agente, Coste, % del total, Sesiones, Llamadas, $/sesión, Caché, Errores, Modelos + Total). Minigráfico: `dailyByAgent` del snapshot repartido por día con `buckets`/`stackSeries` y trazado con `sparkPaths` (`lib/chart.ts`). Modelos por agente (nombres): `get_breakdown(model)` con `agents=[id]` en paralelo (≤ 6 agentes).
- **Por modelo**: aviso parcial → «Reparto del gasto» (donut, centro «{total} con precio») → «Edición y acierto a la primera» → «Ranking de modelos» (Modelo+marca, Coste con barra del acento relativa al más caro —solo con precio; sin él, «Sin precio» o «Local · gratis»—, Llamadas, Sesiones, $/llamada, Caché, Turnos edición, A la primera).
- **Proyectos**: búsqueda + tabla (Proyecto+ruta, Agentes, Ramas, Modelo principal, Sesiones, Tiempo activo, Turnos, Compact., Herramientas · errores, Subagentes, Coste, Último uso; totales) + nota «Haz clic en el nombre de un proyecto para ver su detalle. Las cabeceras con flechas ordenan la tabla.».
- **Detalle de proyecto**: migas → cabecera (nombre, ruta mono, «{rama} · {n} ramas», monogramas) → KPI (Coste · {periodo}, Sesiones, Tiempo activo, Turnos, Compactaciones, Errores de herramientas) → «Gasto diario» (área, «Máx. {x} · media {y}») → fila «Reparto por actividad» / «Coste por modelo» / «Coste por rama» → «Herramientas más usadas» (Llamadas con barra neutra de 5 px relativa a la más usada) → «Sesiones» (Inicio, Sesión, Agente, Rama, Modelo, Duración, Turnos, Compact., Coste; orden en servidor).
- **Detalle de sesión**: migas → etiqueta principal/subagente → ficha de 10 campos (Agente, Proyecto, Rama, Modelo, Inicio · fin, Duración, Coste, Tokens, Acierto de caché, Turnos · compactaciones) → «Coste acumulado» con marcas de compactación → «Turnos» (#, Hora, Actividad, Coste, Llamadas, Tokens (ent. · sal.), Herramientas) → «Subagentes lanzados en esta sesión» solo si `list_sessions` del proyecto devuelve subagentes dentro del intervalo.
- **Por actividad**: «Actividades» (Actividad, Coste+%, Turnos, $/turno, Turnos de edición, A la primera) → heatmap «Actividad por día|semana».
- **Git**: metadatos «{rango} · {n} repositorios locales» → KPI ×4 → «Commits por día y gasto en IA» → «Ramas» → «Últimos commits». Estados vacío / sin git / omitidos.
- **Herramientas**: KPI ×4 → tabla (Herramienta, Agentes, Llamadas, Errores, Tasa de error, barra correctas/errores). Agentes por herramienta: `get_breakdown(tool)` con `agents=[id]` en paralelo.
- **Comandos de shell**: búsqueda → tabla (Comando `$ …`, Llamadas con barra neutra relativa al comando más usado de la tabla, Errores, Tasa de error, Coste asociado) → nota.
- **Skills y subagentes**: KPI ×4 → tablas «Skills» y «Subagentes» (Nombre con barra de 3 px del acento bajo él, relativa a las invocaciones máximas de su tabla; Invocaciones, Coste, Sesiones, Errores).
- **Servidores MCP**: metadatos «{n} servidores · {m} agentes» → KPI (Llamadas MCP, Coste asociado, Sobrecarga de contexto, Coste de la sobrecarga) → tabla expandible (Servidor, Llamadas, Errores, Tasa, Coste, Sobrecarga; al desplegar, cada herramienta con barra neutra de 5 px relativa a la más llamada del servidor y su cifra) → nota de sobrecarga.
- **Tipos de agente**: KPI (Conversación principal, Subagentes, Tipo de subagente más caro) → «Principal frente a subagentes» → «Desglose por tipo de subagente» (Tipo, Agente, Coste con barra del acento relativa al tipo más caro, % del agente).
- **Precios**: cabecera con chip de catálogo + «Actualizar precios» → aviso de fallo → nota de solo lectura → «Requiere atención» → grupos Claude, GPT, OpenCode, Otros (`brandOf`/`compareModels` existentes, plegables) con interruptor «Mostrar modelos sin usar» → «Presupuesto mensual» (barra con marca discontinua en la proyección a fin de mes, tope al final de la barra) y «Presupuesto diario».
- **Ajustes**: índice lateral + secciones de la spec `ajustes`; Apariencia con muestras de derivados (`--accent`, `--accent-soft`, `--accent-muted`, `--accent-line`, `--accent-ink`), escala de 5 niveles y vista previa (mini KPI «Gasto total», segmentos «7 días · 30 días», barra «Presupuesto 37%», área de muestra 300×60 del acento, «Botón primario», «Con foco»). Token de GitHub con el texto «Solo para tener más límite de la API y el calendario exacto. Se guarda solo en este equipo, en settings.json.»
- **Bandeja**: cabecera h44 → «Gasto de hoy · {fecha}» + cifra 44 + «{x}/h ahora · {±pct} vs ayer» → mini área por horas («10:00 14:00 18:00 ahora») → «Top 3 proyectos de hoy» → «Presupuesto diario» (barra `--accent-line`, «{gastado} / {límite}») → botón h38 «Abrir AgentBoard».

### D8. Gráficos SVG propios (`src/components/charts/`)
Componentes: `StackedBars`, `StackedArea` (bandas con `stackedAreaPaths(series, w, h, max)`: área de cada banda sobre la anterior y su borde superior como línea; con un solo punto, banda plana de lado a lado; techo `niceMax(stackedMax(series))`, la mayor suma apilada de un punto), `AreaLine`, `DualAxis`, `Donut`, `HBars`, `Heatmap`, `ContributionCalendar`, `ProgressBar`, `Sparkline` (área + línea sin ejes con `sparkPaths`; decorativo o `role="img"` si lleva etiqueta), `Meter` (barra decorativa `aria-hidden` junto a una cifra en celdas de tabla; acento o neutra `--text-faint`, ancho con `barWidth`). Escalas y geometría en funciones puras de `src/lib/chart.ts` (`niceMax` con pasos 1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10; `barGap(n)` = 3 si n ≤ 40, 2 si ≤ 100, 1 si más; `heatLevel(v, max)` = 0 si v = 0, 1 si < 0.2, 2 si < 0.45, 3 si < 0.7, si no 4; `contribLevel(n)` = 0, 1 (1–3), 2 (4–6), 3 (7–10), 4 (≥ 11); `movingAverage7`). Barras apiladas: segmentos separados 1 px, radio superior 3, eje Y 44 px, hover atenúa al 55 %, tooltip mín. 190 px. Sin transiciones de geometría. Cada gráfico lleva `role="img"` + `aria-label` y un dato tabular equivalente en su pantalla (tabla o leyenda con valores). Se reutiliza la idea de `niceStep`/`tickFormat` actuales pero se reescriben con tests. *Alternativa descartada*: Recharts/visx/ECharts — +100–400 kB, estilos a sobrescribir y el proyecto ya dibuja SVG propio.
Calendario: `src/lib/calendar.ts` construye semanas lunes–domingo terminando en la semana de hoy (`weeks(days, n, today)`), etiquetas de mes en la columna donde cambia el mes, etiquetas de día por idioma (es «L X V», en «M W F», pt «S Q S», fr «L M V»).
Identicon: `src/lib/identicon.ts` — hash FNV-1a 32 bits del login en minúsculas; bits 0–14 deciden las 15 celdas de las 3 columnas izquierdas (5×3), espejadas a 5×5; color `--accent`, vacías `--surface-2`.

### D9. Estados como componentes comunes
`Card` recibe `QuerySnapshot` y pinta: skeleton (sin datos ni error), `ErrorState` («No se pudieron cargar estos datos», mensaje en mono 12, «Reintentar» → `queryStore.invalidate(cmd,key)`), `EmptyState` (título + texto + acción opcional) o el contenido. `PartialNotice` a partir de `summary.unpricedModels` y `list_prices` (`source === "missing"`). `FirstRun` en `App` con `get_data_info` (`calls === 0 && lastScan === null`) hasta `ingest://done`.

### D10. Contratos nuevos (TS en `api.ts`, Rust en `git.rs`/`github.rs`, `serde(rename_all = "camelCase")`)
```ts
export type BranchStatus = "active" | "merged" | "abandoned";
export interface GitBranchRow { projectKey: string; project: string; branch: string; commits: number; costUsd: number; sessions: number; firstTs: number; lastTs: number; status: BranchStatus }
export interface GitCommitRow { hash: string; shortHash: string; subject: string; branch: string | null; projectKey: string; project: string; ts: number; costUsd: number | null }
export interface GitDay { ts: number; commits: number; costUsd: number }
export interface GitOverview {
  gitAvailable: boolean; repos: number; commits: number; commitsPerDay: number;
  activeBranches: number; mergedBranches: number; abandonedBranches: number;
  costPerCommitUsd: number | null; costPerMergedBranchUsd: number | null;
  daily: GitDay[]; branches: GitBranchRow[]; commitsLatest: GitCommitRow[];
  skipped: { project: string; reason: string }[];
}
// api.gitOverview(filter) → invoke("get_git_overview", { filter, tz: tzName() })

export interface ContributionDay { date: string; count: number }
export interface GithubProfile {
  login: string; name: string | null; bio: string | null; publicRepos: number; followers: number;
  days: ContributionDay[]; totalLastYear: number; currentStreak: number; longestStreak: number;
  approximate: boolean; fetchedAt: number; stale: boolean;
}
export type GithubErrorCode = "offline" | "not_found" | "unauthorized" | "rate_limited";
// api.githubProfile(force = false) → invoke("get_github_profile", { force }) ; null = sin cuenta

// BreakdownRow gana: kind?: "skill" | "subagent"
```
Stubs en Rust: `get_git_overview` devuelve el overview vacío (`gitAvailable: true`, ceros, `null`, listas vacías); `get_github_profile` devuelve `None`. Se registran en `generate_handler!` junto a `get_insights`. *Por qué stubs y no detección de «comando inexistente» en la UI*: la UI trata estados reales (vacío/sin cuenta) sin heurísticas sobre mensajes de error, y los cambios posteriores solo sustituyen el cuerpo de dos funciones.
La UI no consume `get_insights`: el comando sigue registrado en el backend y los avisos siguen disponibles en la herramienta de insights del servidor MCP.

### D11. Desglose de skills
`insights::skills_and_agents` agrupa por `(t.detail, CASE WHEN t.tool = 'Skill' THEN 'skill' ELSE 'subagent' END)`, añade `COUNT(DISTINCT t.session_id)` a `sessions` y rellena `BreakdownRow.kind` (`Option<String>`, `skip_serializing_if = "Option::is_none"`). `key` y `label` siguen siendo `detail` (sin cambio para el servidor MCP); una etiqueta usada de las dos formas da dos filas que la UI distingue por `(kind, key)`. El servidor MCP serializa el campo nuevo sin romper.

### D12. Fuentes
`@fontsource/geist-sans` y `@fontsource/geist-mono` (pesos 400/500/600) importados en `src/main.tsx`; se quitan Sora e IBM Plex. Sin red ni CSP nuevo.

### D13. Aviso de versión
Se reutilizan `createUpdater`/`useUpdater`. Se añade el botón «Más tarde» (oculta el aviso en memoria hasta el siguiente arranque) para mantener el comportamiento existente de actualizaciones; el progreso se muestra como «Descargando… {pct}» y luego «Reiniciando…».

### D14. i18n
Claves en español en `i18n.ts`; se añaden todas las nuevas en en/pt/fr y se borran las que ya no usa nadie. Test: un recorrido estático de `src/**/*.tsx` extrae los literales pasados a `t("…")` y comprueba `hasTranslation` en los tres idiomas. Ejemplos en: «Resumen»→«Overview», «Todo de un vistazo»→«Everything at a glance», «Gasto total»→«Total spend», «Ritmo de gasto»→«Spend rate», «Llamadas al modelo»→«Model calls», «Acierto de caché»→«Cache hit rate», «Ahorro gracias a la caché: {x}»→«Saved by caching: {x}», «Gasto en el tiempo»→«Spend over time», «Rango personalizado»→«Custom range», «Desde»→«From», «Hasta»→«To», «Aplicar rango»→«Apply range», «Seleccionar todos»→«Select all», «Todos los proyectos»→«All projects», «Buscar…»→«Search…», «Nuevo»→«New», «Versión {v} disponible»→«Version {v} available», «Actualizar y reiniciar»→«Update and restart», «Local · {n} archivos»→«Local · {n} files».

### D15. Qué se borra y qué se conserva
Se borran `src/App.tsx`, `src/styles.css`, `src/components/**` (incl. `__tests__`, `__golden__`), `src/views/**` (incl. `__tests__`, `__golden__`, `fixture.ts`) y `src/lib/sections.ts`. Se conservan con sus tests: `api`, `query`, `i18n`, `ago`, `cache`, `delta`, `filterStore`, `format`, `live`, `modelBrand`, `pager`, `period`, `updater`, `useData`, `useUpdater`, `virtual`, `src/dev/*`. La lógica de `TodayLive` (`ACTIVE_MS = 15 min`, `todayRanges`, `lastUsedSession`) se mueve con sus tests a `src/lib/today.ts` antes de borrar la vista. Nueva estructura: `src/app/` (App, shell, paleta), `src/screens/` (una carpeta por pantalla), `src/components/` (UI común y `charts/`), `src/styles/`.

## Risks / Trade-offs

- [Paleta categórica fija del diseño: la validación de color da separación justa entre `#7cc4b4`/`#8fb0e8` y `#c9a3e6`/`#7cc4b4` (ΔE normal 11, CVD ~7)] → codificación secundaria obligatoria: monograma o etiqueta junto a cada color, leyendas siempre, separación de 1 px entre segmentos, atenuación en hover y tooltip con valores por serie; la paleta queda como deuda para revisar en el sistema de diseño.
- [Gráfico de doble eje en Git, desaconsejado en visualización] → lo exige el diseño aprobado; mitigación: barras neutras (commits) frente a línea de acento (dólares), cada eje rotulado con su unidad y en el color de su serie, leyenda «Commits · Gasto en IA» y tooltip con ambos valores.
- [Reescritura grande → regresiones funcionales] → la lógica de datos (`api`, `query`, `filterStore`, `useData`) no se toca salvo `compare`/`custom`; tests de comportamiento por pantalla con `invoke` falso y `mock.ts`.
- [`color-mix` no soportado en webviews antiguas] → Tauri 2 usa WebView2/WebKitGTK/WKWebView actuales que lo soportan; sin fallback.
- [N consultas por agente en Por agente y Herramientas] → como mucho 6 agentes, en paralelo y cacheadas por `queryStore`; si se nota, se añade un desglose combinado en el backend.
- [Token de GitHub en `settings.json` en texto plano] → archivo local del usuario con los mismos permisos que la caché; `Debug` enmascarado y sin `tracing` de ajustes; documentado en la interfaz. El llavero del sistema queda fuera por necesitar una dependencia nueva.
- [Tamaño del bundle] → presupuesto: el JS total de `dist/assets` no crece más de un 15 % frente al build previo; se mide en la tarea final.

## Migration Plan

1. Backend aditivo primero (ajustes, `get_insights`, `kind` de skills, stubs): compatible con el frontend antiguo.
2. Mover lógica reutilizable (`today.ts`) y añadir libs puras nuevas con tests.
3. Construir el shell y las pantallas nuevas junto a las viejas; cambiar `main.tsx` a la nueva `App`.
4. Borrar el frontend antiguo y sus tests cuando ninguna importación lo use.
Rollback: revertir los commits del cambio; `settings.json` con los campos nuevos sigue siendo legible por la versión anterior (ignora campos desconocidos).

## Decisiones tomadas durante la implementación

- **Familia tipográfica**: `@fontsource/geist-sans` registra la familia como `"Geist Sans"` (no `"Geist"`), así que `--font-sans` es `"Geist Sans", "Geist", system-ui, sans-serif`.
- **Tests de componentes**: se añaden como dependencias de desarrollo `@testing-library/react`, `@testing-library/dom` y `jsdom` (los tests con DOM declaran `// @vitest-environment jsdom`; el resto sigue en Node). `src/test/setup.ts` limpia el DOM tras cada test. El IPC de Tauri se falsea con `mockIPC` de `@tauri-apps/api/mocks`.
- **Periodo recordado**: el filtro guarda el periodo (incluido el rango personalizado) en `localStorage["agentboard.period"]`; un valor ilegible vuelve a 30 días.
- **Resumen sin reparto por modelo, top proyectos ni insights**: a petición del usuario se quitan las tres tarjetas del Resumen junto con su consulta (`get_insights`, `list_project_summaries` en esta pantalla), `api.insights`, `lib/insights.ts`, sus estilos, sus textos y los avisos del mock. El reparto por modelo sigue en Por modelo y el gasto por proyecto en Proyectos; `get_insights` y la herramienta MCP de insights no cambian. «Reparto por agente» ocupa todo el ancho de la columna principal, sin huecos a 1024, 1280 y 1440 px.
- **Paleta categórica**: el validador de la skill `dataviz` la suspende en modo oscuro (ΔE normal 11 entre `#8fb0e8`/`#7cc4b4`, CVD 4.9 entre `#a8c97f`/`#e89a9a`). Las specs fijan los valores, así que se mantienen con la codificación secundaria ya prevista en Riesgos (monograma o etiqueta, leyenda, separación de 1 px, tooltip con valores).
- **Color de marca por agente**: cada agente se pinta con un token propio `--agent-*` (D1) que `agentStyle(id).color` devuelve en toda la app (monogramas, barras de reparto, series apiladas, minigráficos de «Por agente», leyendas y filtro de agentes); los tintes se derivan del mismo color (`color-mix` al 14 % en el monograma, opacidad 0.15 en el área del minigráfico). Claude Code naranja Anthropic `#d97757`, Codex azul `#4c8df6`, GitHub Copilot magenta `#d96bc0`, Gemini CLI violeta `#8e7cff`, OpenCode gris claro `#c9c9cf` (marca monocroma), Cursor gris azulado `#9fb1c7` (el blanco roto `#e8e8ea` quedaba a ΔE 9 de OpenCode) y cualquier otro `--cat-7`. Todos superan 3:1 sobre `#161618`/`#1c1c1f` sin ajustar luminosidad. El validador `dataviz` marca los grises por croma baja y la cercanía de Cursor con el gris de desconocido (ΔE 4.7) y de Gemini con Codex en deuteranopia (ΔE 1.5): se acepta por ser colores de marca, con la codificación secundaria ya prevista (monograma, nombre, leyenda y tooltip). El acento por defecto `#f2a33a` queda cerca del naranja de Claude por decisión de producto. Los `--cat-*` siguen para modelos, proyectos y tipos de subagente.
- **Mutation testing**: ni `cargo-mutants` ni Stryker están instalados; se hace muestreo manual de mutantes sobre el diff (operadores de comparación, límites y ramas) y se refuerzan los tests cuando un mutante sobrevive.
- **Orden de 6.4**: `AppShell` (`src/app/App.tsx`) recibe pantallas, detalles, `listen` y almacenamiento inyectados (tests). El registro `React.lazy` de pantallas y el cambio de `main.tsx` a la nueva app se hacen cuando las pantallas de los grupos 7–10 existen, para no crear pantallas de relleno.
- **Idioma inicial**: como la app anterior, el idioma se recuerda en `localStorage["language"]` para pintar el primer fotograma en el idioma correcto antes de leer los ajustes.
- **Paleta y proyectos**: la paleta busca entre `list_project_summaries` del filtro (no `list_projects`), porque el detalle de proyecto se abre por la clave del repositorio.
- **Indicador «Actualizando…»**: `QueryStore` cuenta las peticiones en curso (`pending`/`onPending`).
- **Servidores MCP**: la sobrecarga de contexto se muestra como la suma de la sobrecarga de cada servidor (tokens con los que arranca cada sesión). Su coste estimado queda en «—» porque el backend no da un precio por token de entrada separable; se podrá calcular cuando lo exponga.
- **Medias diarias**: la media de Gasto diario y la del gasto diario del detalle de proyecto cuentan todos los días del periodo, también los que no tienen gasto.
- **Modelos sin usar en Precios**: `list_prices` solo devuelve los modelos con llamadas en el filtro; «Mostrar modelos sin usar» añade los modelos con precio de `list_prices` sin filtro (todo el historial) que no tienen llamadas en el periodo, con 0 llamadas. El catálogo completo (miles de modelos) no se lista.
- **Ajustes**: cada cambio se guarda al momento (el acento, con 400 ms de espera; importes, al salir del campo), sin botón «Guardar» global; la cuenta de GitHub sí tiene «Guardar» porque usuario y token van juntos. Todo guardado parte de los ajustes completos, así que los valores que la pantalla no muestra se conservan.
- **Errores del perfil de GitHub**: el comando rechaza con un texto; el panel busca en él el código (`offline`, `not_found`, `unauthorized`, `rate_limited`). Solo `offline` ofrece «Reintentar»; con los demás, reintentar no cambiaría el resultado.
- **Disposición del panel de GitHub**: se resuelve solo con CSS (media query a 1280 px): por debajo, banda encima del contenido; desde 1280 px, columna derecha de 400 px fija al desplazar.
- **Ritmo de la bandeja**: «{$}/h ahora» es el gasto de los últimos 60 minutos. La variación frente a ayer compara con ayer hasta la misma hora.
- **Orden del grupo 11**: se retiró el frontend anterior antes de traducir, para que la extracción de textos solo vea el código nuevo. Las claves que se traducen más tarde con `t(variable)` (tablas de etiquetas) se marcan con `msg("…")`, una función identidad que el test de extracción reconoce. Las tablas exportadas (`NAV_GROUPS`, `PERIODS`, `PRESETS`) se comprueban importándolas. Las etiquetas de actividad (Coding, Debugging…) son nombres de categoría y no se traducen, como antes.
- **Ganchos del arnés de rendimiento**: la nueva app lleva `data-perf` en la navegación (`nav-{id}`), los periodos (`period-{kind}`), el menú de agentes (`agents`) y cada agente (`agent-{id}`), los mismos que usaba el arnés.
- **Recorrido 12.3**: se hizo con Chrome headless (protocolo de DevTools) sobre el servidor de desarrollo ya abierto, con `?probe=1`: 14 pantallas, detalle de proyecto y de sesión y paleta, a 1024, 1280 y 1440 px, en los cuatro idiomas; bandeja a 360 px; acento en vivo (#f2a33a → #57c785). Solo apareció un desborde: el estado «Actualizado hace…» recortado en español, ya corregido.
- **Límite de errores por pantalla**: un error al pintar una pantalla no desmonta la app. `AppShell` envuelve la pantalla activa (con su `Suspense`) en `ErrorBoundary` (`src/components/ErrorBoundary.tsx`) con `key` = pantalla + proyecto + sesión, así que se reinicia al navegar; muestra `ErrorState` con «Algo salió mal», el mensaje y «Reintentar» (reinicia el límite), y registra el error con `console.error`. Barra lateral, barra superior y paleta siguen activas. `main.tsx` añade un `RootBoundary` de último nivel (ventana principal y bandeja) con «Algo salió mal» y «Recargar», para que ninguna ventana quede vacía.
- **Tarjetas rectas con borde en degradado** (estilo «Grafito» del frontend anterior): `.card` y `.kpi` (y con ellas KPI, panel de GitHub, tarjetas de agente, Git, Precios, Ajustes, detalles y la vista previa de Apariencia) tienen `--radius-card: 0` y un borde transparente de 1 px sobre el que un `::before` absoluto pinta `linear-gradient(135deg, var(--card-edge), transparent 40%, transparent 65%, var(--border))`, recortado al anillo con `mask-composite: exclude`; se ven dos «L», acento arriba a la izquierda y gris abajo a la derecha. `--card-edge` vale `var(--accent)`, así que sigue al acento de Ajustes; `.card-danger` lo cambia a `--error`. Ninguna tarjeta hace scroll propio (las tablas se desplazan en `.table-scroll` interior), por eso basta el pseudo-elemento y no hace falta `border-image`. Se conserva el fondo `--surface-1`: probado también transparente como el anterior, pero con el tramo central del borde desvanecido las tarjetas perdían el contorno y el Resumen se leía peor. Los menús emergentes conservan su radio con `--radius-popover: 10px`; las cajas punteadas internas (agente excluido, vista previa) pasan a radio 0; botones, chips, entradas, avatares, puntos y monogramas no cambian.
- **Claves de caché y forma del dato**: `queryStore` guarda los datos por `cmd|clave` y sobrevive a la recarga en caliente; si una consulta cambia la forma de su dato, cambia también su `cmd` (`model_names_per_agent`, antes recuentos en `models_per_agent`; `today_live_hourly`, al añadir `hourly`).
- **Raíces de logs por plataforma**: «Por agente» mostraba OpenCode con 0 llamadas en Windows porque solo se buscaba en `%APPDATA%\\opencode`; OpenCode sigue XDG en todas las plataformas. Raíces de OpenCode: `$XDG_DATA_HOME/opencode`, `~/.local/share/opencode` y `data_dir()/opencode` (compatibilidad), sin duplicados. Claude Code: `CLAUDE_CONFIG_DIR/projects` si está definida; si no, `~/.claude/projects` y `$XDG_CONFIG_HOME/claude/projects` (por defecto `~/.config/claude`). Codex (`CODEX_HOME`), Copilot (`COPILOT_HOME`), Gemini (`GEMINI_CLI_HOME`) y Cursor (`~/.cursor`) ya eran iguales en las tres plataformas. Las funciones de raíces reciben home, `data_dir` y variables inyectadas (tests sin tocar el entorno). `logRoot` es la primera raíz que existe (`register_agents`, en cada escaneo completo); una base nueva en otra raíz no tiene estado guardado y se lee entera sin reingesta manual.
