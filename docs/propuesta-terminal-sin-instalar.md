# Propuesta: descargar una CLI ligera y abrirla con una sola palabra

## La idea, ya corregida

Sí: es exactamente eso. La persona **descarga una vez** una herramienta
pequeña de terminal —no la app de escritorio completa— y a partir de ahí
solo tiene que escribir **una palabra** en su terminal para abrir la
interfaz:

```text
agentboard
```

```text
┌ AgentBoard ───────────────────────── periodo: 30d ─┐
│ Hoy: $1,24   Mes: $38,10   Proyección: $51,20      │
│                                                    │
│  Agente        Coste   Llamadas  Sesiones  Caché   │
│  Claude Code   $24,10     1.204        38     82 % │
│  Codex         $ 9,80       512        21     74 % │
│  OpenCode      $ 4,20       301        12     69 % │
│                                                    │
│  [Tab] Resumen · Agentes · Proyectos · Modelos     │
│  [↑↓] moverse   [/] filtrar   [q] salir            │
└────────────────────────────────────────────────────┘
```

Al escribir `agentboard` se abriría dentro de la propia terminal la
misma información que muestra la app: coste de hoy y del mes, tokens,
sesiones, agentes, modelos, proyectos y actividad. Al pulsar `q` se
sale y queda en la terminal, sin ventanas ni bandeja del sistema.

## Cómo funcionaría, paso a paso

1. **Descarga (una sola vez).** El usuario descarga la CLI desde GitHub
   Releases, como hoy descarga la app o el servidor MCP suelto. Sería
   un binario único y ligero (`agentboard.exe` en Windows, `agentboard`
   en macOS y Linux), sin WebView ni interfaz gráfica.
2. **Queda en el PATH.** El instalador —o el gestor de paquetes— deja
   ese binario en una carpeta que ya está en el `PATH` del sistema.
   Esto es lo que hace posible la «sola palabra»: el sistema encuentra
   `agentboard` igual que encuentra `git` o `claude`.
3. **Uso diario (una palabra).** Desde cualquier terminal y cualquier
   carpeta:

   ```text
   agentboard
   ```

   La CLI lee los logs locales de los agentes (los mismos que lee la
   app), calcula los datos y pinta la interfaz en la terminal. Todo en
   local, como la app y el MCP: ningún dato sale de la máquina.

Sin la descarga inicial esto no es posible: los datos viven en logs del
disco (`~/.claude`, `~/.codex`, …) que ni un navegador ni un servidor
remoto pueden leer, así que algún binario nuestro tiene que estar en el
equipo. La diferencia con la app es que aquí se descarga solo la parte
de terminal, mucho más pequeña y sin nada que configurar.

## Vías de descarga (todas acaban en la misma palabra)

| Sistema | Descarga inicial (una vez) | Después, siempre |
| --- | --- | --- |
| Windows | Instalador ligero o `winget install AgentBoard.CLI` | `agentboard` |
| macOS | `brew install agentboard-cli` o el binario de Releases | `agentboard` |
| Linux | Paquete, script de instalación o el binario de Releases en `~/.local/bin` | `agentboard` |
| Con Node (opcional) | `npm install -g agentboard` | `agentboard` |

La vía principal sería el binario de GitHub Releases por sistema, igual
que hoy se publica `AgentBoard-MCP_<versión>_<sistema>` suelto. Los
gestores de paquetes (`winget`, Homebrew, npm) son envoltorios que
descargan ese mismo binario y lo dejan en el `PATH`.

Como extra, quien no quiera instalar nada podría seguir probándolo con
`npx -y agentboard`, que descarga el binario de forma temporal en cada
primera ejecución; pero el uso normal y rápido es el instalado: una
palabra y se abre al instante, sin esperar descargas.

## Qué se reutiliza (casi todo ya existe)

No hay que construir un segundo AgentBoard:

- El núcleo Rust (`providers/`, `ingest/`, `queries/`, `pricing/`) no
  depende de la ventana: el servidor MCP (`src-tauri/mcp/`) ya lo usa
  sin abrir la app y responde las mismas preguntas.
- La CLI sería **un tercer binario del mismo workspace**, junto a la app
  Tauri y a `agentboard-mcp`, que pide los datos con las mismas
  consultas y los pinta en la terminal.
- El catálogo de precios y la caché SQLite se comparten con la app: si
  el usuario también tiene la app instalada, la CLI lee la misma caché;
  si no, trabaja con su propia caché en la carpeta de datos.

## Qué mostraría la primera versión

Paridad con lo esencial del panel, en pestañas navegables con teclado:

1. **Resumen**: KPIs de hoy y del mes, proyección y top de proyectos,
   modelos y actividades.
2. **Agentes / Proyectos / Modelos**: las mismas tablas que «By Agent»,
   «By Project» y «By Model».
3. **Diario**: gasto por día del periodo.
4. **Sesiones**: lista y detalle de una sesión con su coste acumulado.

Y lo que la terminal hace mejor que la app: modos no interactivos para
scripts y para pegar resultados en un chat o un issue.

```bash
agentboard resumen --periodo 30d   # tabla de texto y salida
agentboard resumen --json          # lo mismo, en JSON
agentboard --version               # versión instalada
```

Filtros equivalentes a la barra superior (`--periodo hoy|7d|30d|90d|all`,
`--agente`, `--proyecto`), refresco en vivo cuando cambian los logs (el
mismo vigilante `notify` que ya usa la app) y salida limpia sin TTY:
si no hay terminal interactiva, imprime la tabla y termina.

Para actualizar bastaría repetir la descarga o usar el gestor de
paquetes (`winget upgrade`, `brew upgrade`, `npm update -g`); más
adelante la propia CLI podría avisar si hay una versión nueva, como
hace hoy la app desde Ajustes.

## Fases

1. **Binario `agentboard`** en el workspace con modo resumen en texto
   plano y `--json`; sin TUI todavía. Ya se puede descargar, dejar en
   el `PATH` y abrir con una palabra.
2. **TUI** con las cuatro pestañas de arriba, filtros y refresco en
   vivo.
3. **Publicación**: binarios por sistema en cada GitHub Release junto a
   los actuales, paquetes en `winget`/Homebrew/npm, y una línea en el
   README junto a «Instalación»: «¿Prefieres la terminal? Descarga la
   CLI y escribe `agentboard`».

## Riesgos y decisiones abiertas

- **Que el binario quede en el `PATH` sin pedir permisos de
  administrador** en Windows: instalar en `%LOCALAPPDATA%` y añadir esa
  carpeta al `PATH` del usuario, sin tocar el del sistema.
- **Peso de la descarga**: al no llevar WebView ni recursos gráficos,
  la CLI debería ser bastante más ligera que la app; conviene medir el
  binario del MCP actual como referencia antes de prometer una cifra.
- **Nombre del binario**: `agentboard` a secas, para que la palabra sea
  la misma que el producto; la app de escritorio seguiría
  instalándose como hasta ahora y no habría conflicto, porque son
  binarios distintos en carpetas distintas.
- **Nada se sube**: la CLI, igual que la app y el MCP, solo lee los
  logs en local; la única petición de red es, como en la app, el
  catálogo público de precios.

## Qué no es esta propuesta

No sustituye a la app: sin bandeja del sistema, sin gráficos ricos y sin
ajustes visuales. Es la misma información por terminal para quien vive
en ella: descarga una vez, y después solo escribe `agentboard`.
