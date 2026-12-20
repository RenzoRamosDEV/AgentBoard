<div align="center">

<img src="src/assets/app-icon.png" alt="Logo de AgentBoard" width="120">

# AgentBoard

**El panel de coste y actividad de tus agentes de código, en local.**

Reúne en una sola vista qué hacen Claude Code, Codex, Copilot, Cursor, Gemini, Muse Code y OpenCode
—y cuánto cuestan— leyendo los logs que ya tienen en el ordenador. Tus datos no salen de la
máquina; las únicas peticiones de red son un GET anónimo (sin datos del usuario) al catálogo público de precios de LiteLLM, como mucho una vez cada 24 h, y, solo si conectas tu cuenta de GitHub, las del inicio de sesión y las de tu perfil (ver [Peticiones de red](#peticiones-de-red)).

**[Documentación](https://docs.portafolio-renzoramos.com/agentboard/) · [Descargar](https://github.com/RenzoRamosDEV/AgentBoard/releases/latest)**

![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-7-3178C6?logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-8-646CFF?logo=vite&logoColor=white)
![SQLite](https://img.shields.io/badge/SQLite-cach%C3%A9%20local-003B57?logo=sqlite&logoColor=white)
![MCP](https://img.shields.io/badge/MCP-24%20herramientas-000000)
![CI](https://github.com/RenzoRamosDEV/AgentBoard/actions/workflows/ci.yml/badge.svg)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)

</div>

---

## Qué es

Los agentes de código —Claude Code, Codex, Copilot, Cursor, Gemini, Muse Code, OpenCode— generan mucha
actividad: llamadas al modelo, tokens, sesiones, herramientas y comandos, y con ello un gasto
que normalmente queda **repartido, opaco y encerrado en cada herramienta**. No hay un sitio que
responda de un vistazo *cuánto llevo gastado este mes*, *qué modelo me sale más caro* o *en qué
se me va el tiempo del agente*.

**AgentBoard es una aplicación de escritorio que responde justo eso.** Cada uno de esos agentes
deja registros (logs) en el ordenador; AgentBoard los **lee, los cruza y los presenta** en un
panel con coste, tokens, sesiones, actividad, herramientas, modelos y proyectos. Todo el trabajo
ocurre en la máquina:

- **Local y privado** — sin proxy, sin claves de API, sin telemetría. Ningún dato tuyo sale del
  equipo: las únicas peticiones de red son un GET anónimo (sin datos del usuario) al catálogo público de precios de LiteLLM, como mucho una vez cada 24 h, y, solo con la cuenta de GitHub conectada, las del inicio de sesión y las de su perfil (ver [Peticiones de red](#peticiones-de-red)).
- **Solo lectura** — lee los logs que ya existen; no toca ni interfiere con el trabajo de los agentes.
- **Caché local reconstruible** — lo leído de los logs se guarda en una caché **SQLite** en la
  carpeta de datos del usuario, solo legible por él, para que el arranque lea solo lo nuevo. Solo
  contiene lo que ya está en los logs (nunca el texto de prompts ni respuestas) y puede borrarse
  en cualquier momento: se reconstruye leyendo los logs. Con **«Solo memoria»** (Ajustes → Datos)
  no se guarda en disco nada tuyo salvo los ajustes: solo queda además la copia del catálogo
  público de precios (`pricing-cache.json`), que no contiene datos del usuario.

## Para qué sirve

- **Controlar el gasto** — ver el coste del día y del mes, la proyección a fin de mes y un aviso
  al acercarse al presupuesto.
- **Entender el uso** — saber qué agente y qué modelo se usan más, y con qué eficiencia de caché.
- **Ver en qué se trabaja** — el reparto por actividad (coding, testing, debugging…), por
  proyecto y por rama de git.
- **Detectar fricción** — qué herramientas y comandos fallan más.
- **Consultarlo desde otro agente** — vía un servidor MCP, un agente puede preguntar estos datos
  en medio de una conversación.

---

## El panel

<div align="center">

<img src="docs/screenshots/panel.png" alt="Resumen de AgentBoard: KPIs, gasto diario por agente, Hoy en directo y top de proyectos, modelos y actividades" width="100%">

</div>

| | |
|:---:|:---:|
| **Daily Activity** | **By Agent** |
| <img src="docs/screenshots/daily.png" alt="Gasto por día: cifras del periodo, tabla por día y gráfico de coste" width="100%"> | <img src="docs/screenshots/by-agent.png" alt="Coste, llamadas, sesiones y cache hit por agente, con reparto, ranking y evolución" width="100%"> |
| **By Project** | **By Model** |
| <img src="docs/screenshots/by-project.png" alt="Coste por proyecto con sesiones, llamadas y overhead de contexto" width="100%"> | <img src="docs/screenshots/by-model.png" alt="Coste, llamadas, cache hit y 1-shot por modelo" width="100%"> |
| **Proyectos** | **Precios y presupuestos** |
| <img src="docs/screenshots/proyectos.png" alt="Listado de proyectos con agentes, ramas, sesiones, tiempo activo, compactaciones y coste" width="100%"> | <img src="docs/screenshots/precios.png" alt="Precios por modelo del catálogo, agrupados por marca, con presupuestos mensual, diario y por proyecto o agente" width="100%"> |

---

## Qué muestra

Un panel lateral con los apartados agrupados, una barra superior con los filtros y cada apartado
con su tabla y su gráfico.

| Grupo | Apartado | Qué muestra |
| --- | --- | --- |
| **Coste** | 📊 Resumen | KPIs, gasto diario por agente (por hora con «Hoy»), «Hoy en directo» y top de proyectos, modelos y actividades |
| | 📅 Daily Activity | Cuánto se gasta cada día |
| | 🤖 By Agent | Qué agente se usa más y cuánto cuesta cada uno |
| | 📁 By Project | Coste por proyecto (y por rama al elegir uno), con el *overhead* de contexto |
| | 🧠 By Model | Coste, cache hit y llamadas por modelo |
| | 🌿 Git | Commits y coste en IA de los repos locales (ramas activas, fusionadas y abandonadas, commits por día, coste medio por commit) y las pull requests abiertas de sus repos de GitHub, con su detalle (descripción, conversación y diff) y el botón «Mergear», que las abre en GitHub |
| **Trabajo** | 🧾 Proyectos | Cada proyecto con sus agentes, ramas, sesiones, tiempo activo, compactaciones y coste |
| | 🧭 By Activity | Coding, testing, debugging, exploración, conversación… y el porcentaje *1-shot* |
| **Herramientas** | 🔧 Tools · Shell Commands | Uso y errores por herramienta y por comando |
| | ✨ Skills & Agents · MCP Servers · Agent Types | Skills, subagentes y servidores MCP |
| **Configuración** | 🏷️ Precios y presupuestos | Precios por modelo y presupuestos |
| | ⚙️ Ajustes | Idioma y datos (caché) |

### Filtrar y moverse

- **Periodo** — hoy, 7, 30, 60 o 90 días, o todo el historial.
- **Agentes y proyectos** — se detectan solos y se filtran desde la barra superior.
- **Comparar con el periodo anterior** — variación en los KPIs y en el top de proyectos, y
  línea discontinua en el gráfico diario.
- **Buscador rápido** (`Ctrl K` / `Cmd K`) — salta a un apartado, un proyecto o una sesión reciente.
- **En vivo** — un vigilante de archivos relee los logs en cuanto cambian; «Hoy en directo» muestra
  el gasto del día, el ritmo de la última hora y la sesión activa (o la última usada).

### Proyectos y sesiones

El detalle de un proyecto reúne su coste acumulado por día, actividades, modelos, ramas, sesiones y latencia
por herramienta. Al abrir una sesión se ve el **coste acumulado** llamada a llamada con las
**compactaciones de contexto** marcadas, cada turno con su actividad y coste, y la latencia
**p50 / p95** de cada herramienta.

### Precios y presupuestos

- Modelos agrupados en secciones plegables (**Claude**, **GPT**, **OpenCode** y **Otros**),
  ordenados por familia y versión; los que **no tienen precio** quedan arriba.
- Precios de solo lectura (USD por millón de tokens, con lectura y escritura de caché) del
  **catálogo de LiteLLM**, con el **origen** de cada uno (LiteLLM, snapshot, manual, models.dev,
  local gratis, coste del agente o falta precio). Los modelos locales (Ollama, LM Studio, GGUF)
  sin precio en el catálogo cuestan 0.
- **Estado del catálogo** (en vivo, en caché o integrado, con su fecha) y botón **«Actualizar
  precios»**; un catálogo nuevo recalcula los costes al momento.
- **Presupuestos** mensual, diario y por proyecto o agente, con avisos al 80 % y al 100 %.

### Además

- **Bandeja del sistema** con el gasto del mes y su proyección al pasar el ratón, el de hoy en el
  menú y un **panel de hoy** emergente. Al cerrar la ventana, la app sigue ahí.
- **Dos temas**, «Gris piedra» (el de las instalaciones nuevas, con acento blanco) y «Oscuro»,
  con color de acento ajustable, e interfaz en español, inglés, portugués o francés (o el
  idioma del sistema).

---

## Qué usa

| Capa | Tecnología | Por qué |
| --- | --- | --- |
| Escritorio | **Tauri 2** | Un solo binario nativo para Linux, Windows y macOS, ligero (usa el WebView del sistema) |
| Núcleo | **Rust** | Lee y agrega los logs rápido y con seguridad de memoria |
| Base de datos | **SQLite (rusqlite)** | Caché local reconstruible (o solo en memoria), agregados diarios y consultas SQL |
| Interfaz | **React + TypeScript + Vite** | Panel, tablas y gráficos hechos a medida |
| En vivo | **notify** | Vigila las carpetas de logs y relee al vuelo |
| Integración | **Model Context Protocol** | Expone los datos a cualquier agente compatible |
| Especificación | **OpenSpec** | Cada cambio se describe antes de implementarse (`openspec/`) |

---

## Cómo está montado

```
┌──────────────────────────┐        ┌──────────────────────────┐
│  Interfaz (React + TS)   │        │  Agente de IA            │
│  panel, tablas, gráficos │        │  (Claude Code, Codex…)   │
└────────────┬─────────────┘        └────────────┬─────────────┘
             │ comandos Tauri                     │ MCP (stdio)
             ▼                                     ▼
        ┌─────────────────────────────────────────────────┐
        │  Núcleo en Rust                                  │
        │  providers · ingesta · consultas · precios       │
        └────────────────────────┬────────────────────────┘
                                 │ escanea (solo lectura)
                                 ▼
   caché SQLite (disco o memoria)  ◀── logs de los agentes en disco
```

- **Un módulo por agente** (`providers/`): detecta el agente, sabe dónde están sus logs y parsea
  sus registros a unos tipos comunes (sesiones, llamadas, turnos, usos de herramienta).
- **Ingesta incremental** por offsets: releer solo procesa lo nuevo y cada llamada se identifica
  por su `message_id`, así que nunca duplica. Un único escritor confirma por lotes; la interfaz
  lee por conexiones aparte, de agregados diarios cuando el periodo son días completos.
- **Caché fiel a los logs**: si un log desaparece, se sustituye o encoge, sus datos se retiran y
  la caché dice lo mismo que leer los logs presentes desde cero. Con **«Conservar el historial»**
  (Ajustes → Datos, desactivado por defecto) lo ya leído se queda aunque el agente borre o rote
  sus logs o se elimine una sesión de OpenCode; un log sustituido o truncado se relee y lo nuevo
  se añade sin duplicar. **«Reconstruir caché»** pierde lo conservado de logs que ya no existen.
- **Consultas** agregadas (SQL) que alimentan cada apartado, respetando el filtro común.
- **Precios** por modelo del catálogo de LiteLLM (caché de 24 h o integrado) para calcular coste
  y ahorro por caché.
- **Servidor MCP** aparte que reutiliza todo lo anterior.

Detalle completo en la [wiki](docs/wiki/Home.md) y en [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

## De dónde salen los datos

| Agente | Origen |
| --- | --- |
| Claude Code | `~/.claude/projects/**/*.jsonl` (o `$CLAUDE_CONFIG_DIR`) |
| Codex CLI | `~/.codex/sessions/**/rollout-*.jsonl` y `~/.codex/archived_sessions/` (o `$CODEX_HOME`) |
| GitHub Copilot CLI | `~/.copilot/session-state/*/events.jsonl` (o `$COPILOT_HOME`) |
| Cursor CLI | `~/.cursor/projects/*/agent-transcripts/*/*.jsonl` |
| Gemini CLI | `~/.gemini/tmp/*/chats/session-*.jsonl` (o `$GEMINI_CLI_HOME`) |
| Muse Code (Meta) | `~/.local/share/muse/sessions/AAAA/MM/DD/<id>/session.jsonl` y sus `subagent/*/session.jsonl` (o `$XDG_DATA_HOME/muse/sessions`); en Windows se busca en `%USERPROFILE%\.local\share\muse\sessions` y después en `%APPDATA%\muse\sessions` y `%LOCALAPPDATA%\muse\sessions` (rutas no documentadas por Meta). Si el log no trae el modelo, las llamadas quedan como `muse-code-unknown`, sin precio |
| OpenCode | `opencode.db` en la carpeta de datos de OpenCode: `~/.local/share/opencode/` (Linux), `~/Library/Application Support/opencode/` (macOS), `%APPDATA%\opencode\` (Windows) |

Un agente aparece en la lista si está instalado, aunque aún no tenga sesiones; sus datos salen
en cuanto existan. El texto de los prompts y las respuestas no se guarda en ningún sitio.

La sección **Git** ejecuta el `git` instalado sobre las carpetas de los proyectos **en modo solo
lectura**: solo subcomandos de consulta (`rev-parse`, `symbolic-ref`, `for-each-ref`, `log`,
`name-rev`…), sin red, sin escribir en los repos, sin pedir credenciales y con un límite de 10 s
por invocación (un repo que lo supera se omite y se avisa). Si git no está instalado, la sección
lo indica. Solo cuenta los commits cuyo email de autor es uno de los emails verificados (o el
`noreply`) de la cuenta de GitHub conectada; sin cuenta conectada pide conectarla y no lanza git.

Sus **pull requests** son las abiertas (de cualquier autor) del repo de GitHub al que apunta el
remoto `origin` de cada proyecto (`git config --get remote.origin.url`, en https o ssh; los
remotos de otros hosts se omiten y un repo compartido por varios proyectos se pide una vez).
Respetan el filtro de proyectos y el periodo, por su fecha de creación. «Mergear» no fusiona
nada: abre la pull request en github.com, en el navegador. Los repos privados solo se ven si la
cuenta conectada tiene acceso a ellos; si no, se avisa del repo que no se pudo consultar.

### La caché

| Sistema | Ruta |
| --- | --- |
| Linux | `~/.local/share/agentboard/cache.sqlite`, `pricing-cache.json` y `github-cache.json` (o en `$XDG_DATA_HOME/agentboard/`) |
| macOS | `~/Library/Application Support/agentboard/cache.sqlite`, `pricing-cache.json` y `github-cache.json` |
| Windows | `%APPDATA%\agentboard\cache.sqlite`, `pricing-cache.json` y `github-cache.json` |

Junto a ella pueden aparecer `cache.sqlite-wal`, `cache.sqlite-shm` y `cache.sqlite-journal`. `pricing-cache.json` es la
copia del catálogo de precios de LiteLLM (se descarga como mucho una vez cada 24 h; si se borra,
se usa el catálogo integrado hasta la siguiente descarga). En Unix la carpeta es `0700`
y los archivos `0600`. Para borrarla: **Ajustes → Datos → Reconstruir caché**, activar **«Solo
memoria»** (borra `cache.sqlite` y `github-cache.json` y deja de guardarlos; si una consulta en
curso la tiene abierta, la borra al terminar esta o, como tarde, en el siguiente arranque; el
catálogo de precios, que es público, se sigue guardando) o, con la app cerrada, borrar esos tres archivos. Si la
caché está dañada o es de otra versión, la app la borra y la reconstruye sola. Si se vuelve a una
versión de AgentBoard sin caché, esta la ignora y el archivo puede borrarse a mano.

---

### Peticiones de red

Además del catálogo de precios, la app solo habla con GitHub, y solo si conectas tu cuenta en
**Ajustes → Cuenta de GitHub** con **«Conectar con GitHub»** (OAuth *Device Flow*: la app muestra
un código, lo escribes en `https://github.com/login/device` y autorizas a AgentBoard; nunca se
escribe una contraseña ni un token a mano):

| Petición | Cuándo | Qué se envía |
| --- | --- | --- |
| `POST https://github.com/login/device/code` | Al pulsar «Conectar con GitHub» | El `client_id` público de la app y los permisos `read:user user:email` |
| `POST https://github.com/login/oauth/access_token` | Mientras esperas a autorizar, al ritmo que marca GitHub | El `client_id` y el código de dispositivo; nunca un secreto de cliente |
| `GET https://api.github.com/user` | Al conectar y al pedir el perfil | El token |
| `GET https://api.github.com/user/emails` | Al conectar, para saber qué commits son tuyos | El token |
| `POST https://api.github.com/graphql` | Al pedir el perfil: calendario de contribuciones | El token |
| `GET https://avatars.githubusercontent.com/…` | Tras el perfil, para la imagen de perfil (tamaño pequeño) | Nada más que la URL del avatar; nunca el token |
| `GET https://api.github.com/repos/{owner}/{repo}/pulls?state=open` | Al abrir Git: pull requests abiertas de cada repo de los proyectos (páginas de 100, hasta 10) | El token, si hay cuenta conectada |
| `GET https://api.github.com/repos/{owner}/{repo}/pulls/{n}`, `…/pulls/{n}/files`, `…/pulls/{n}/comments` y `…/issues/{n}/comments` | Al abrir el detalle de una pull request | El token, si hay cuenta conectada |

- **Cuándo.** Al conectar la cuenta y al abrir el Resumen con la cuenta conectada, como mucho una
  vez por hora salvo al pulsar «Reintentar»; nunca en segundo plano.
- **El token** se guarda en el **almacén de credenciales del sistema** (Credential Manager en
  Windows, Llavero en macOS, Secret Service en Linux) y nunca en `settings.json`, que solo guarda
  el login y los emails de la cuenta. Solo viaja a `https://api.github.com/`, no se siguen
  redirecciones y no aparece en registros, cachés ni mensajes de error. Un token que una versión
  anterior hubiera dejado en `settings.json` se mueve al almacén al arrancar.
- **En Linux** hace falta un servicio de Secret Service en marcha (GNOME Keyring o KWallet, por
  ejemplo); sin él, la conexión falla con «No se pudo acceder al almacén de credenciales del
  sistema».
- **Dónde se cachea.** El perfil, el calendario y el avatar (como data URL) se guardan en
  `github-cache.json`, en la carpeta de datos; con **«Solo memoria»** viven solo en memoria y el
  archivo se borra. Sin red se muestra la última copia. Las pull requests y su detalle se guardan
  solo en memoria durante 5 minutos (cambiar de periodo no vuelve a pedirlas; «Reintentar» sí) y,
  sin red o con el límite de GitHub agotado, se muestra la última copia.
- **Cómo desconectar y revocar.** **Ajustes → Cuenta de GitHub → «Desconectar»** borra el token
  del almacén, el login y los emails de los ajustes y la caché del perfil; después, **«Revocar el
  acceso en GitHub»** abre la página de GitHub donde se retira el permiso de la app.
- El servidor MCP no expone el perfil de GitHub ni lee el token: para `get_git_overview` usa solo
  los emails guardados en `settings.json`.

## Servidor MCP

`agentboard-mcp` expone los mismos datos a cualquier agente por Model Context Protocol (stdio),
**sin necesitar la app abierta**. Responde a la negociación JSON-RPC de inmediato y carga los
logs en memoria con la primera consulta de datos. Así un agente puede preguntar «¿cuánto llevo
gastado este mes?» o «¿qué modelo me sale más caro?» durante una conversación.

**Viene incluido en la app.** Al instalar AgentBoard, el servidor queda junto al ejecutable:

| Sistema | Ruta del servidor MCP |
| --- | --- |
| Linux (`.deb` / `.rpm`) | `/usr/bin/agentboard-mcp` |
| Windows (`.msi`) | `C:\Program Files\AgentBoard\agentboard-mcp.exe` |
| Windows (`-setup.exe`) | `%LOCALAPPDATA%\AgentBoard\agentboard-mcp.exe` |
| macOS | `/Applications/AgentBoard.app/Contents/MacOS/agentboard-mcp` |

También se publica suelto en cada release (`AgentBoard-MCP_<versión>_<sistema>`), útil con el
AppImage o si solo se quiere el MCP. Registro en Claude Code:

```bash
claude mcp add agentboard -- /usr/bin/agentboard-mcp
```

Ofrece **24 herramientas**:

| Para | Herramientas |
| --- | --- |
| Resumen y series | `get_summary`, `get_daily`, `get_hourly`, `get_data_info` |
| Actualización del historial | `refresh` |
| Desgloses de coste | `get_cost_by_agent`, `get_cost_by_model`, `get_cost_by_project`, `get_cost_by_branch`, `get_activity`, `get_git_overview` |
| Uso | `get_tools`, `get_shell_commands`, `get_skills`, `get_mcp_servers`, `get_agent_types` |
| Proyectos y sesiones | `list_projects`, `get_projects`, `get_project_detail`, `get_sessions`, `get_session_detail` |
| Agentes, precios y avisos | `list_agents`, `get_prices`, `get_insights` |

`get_data_info` incluye `lastScanCompletedAt`, la fecha del último escaneo completado en
milisegundos desde el epoch. `refresh` relee los cambios de forma incremental, con un mínimo
de 30 segundos entre intentos. Si falla, las consultas siguen usando el historial anterior.

`get_insights` devuelve avisos automáticos del periodo (compactaciones, un modelo caro en tareas
sencillas, herramientas que fallan, picos de gasto, caída del cache hit…) y `get_git_overview`, el
coste en IA por rama y por commit de los repos git locales (leídos en modo solo lectura). Casi todas admiten un
filtro opcional de `period` (`today`, `7d`, `30d`, `60d`, `90d`, `all`), `agents`, `projects` y
`no_project`. Es un servidor MCP estándar: sirve para Claude Code, Codex, Gemini, Cursor,
OpenCode… Guía completa en la [wiki del MCP](docs/wiki/Servidor-MCP.md).

---

## Instalación

Descarga el instalador de tu sistema desde
[**Releases**](https://github.com/RenzoRamosDEV/AgentBoard/releases):

| Archivo | Qué es |
| --- | --- |
| `AgentBoard-App_<versión>_linux_…` (`.AppImage`, `.deb`, `.rpm`) | La app para Linux (incluye el MCP) |
| `AgentBoard-App_<versión>_windows_…` (`.msi`, `-setup.exe`) | La app para Windows (incluye el MCP) |
| `AgentBoard-App_<versión>_macos_universal.dmg` | La app para macOS universal (incluye el MCP) |
| `AgentBoard-MCP_<versión>_<sistema>` | Solo el servidor MCP, para registrarlo en un agente |

> [!NOTE]
> Los binarios de Windows y macOS van sin firmar; la primera vez el sistema pedirá confirmación
> (SmartScreen / Gatekeeper).

---

## Desarrollo

Requisitos: Node.js 22.12+, Rust estable, Python 3 (genera los datos sintéticos de varios tests) y,
en Linux, WebKitGTK 4.1.

```bash
npm ci
npm run tauri dev     # app con recarga en caliente
npm run dev           # solo la interfaz en el navegador, con datos de ejemplo (sin Rust)
npm test              # tests del frontend (vitest)
```

Backend y servidor MCP:

```bash
cargo test  --manifest-path src-tauri/Cargo.toml --workspace
cargo build --manifest-path src-tauri/Cargo.toml -p agentboard-mcp
```

Cada Pull Request compila y prueba en **Linux, Windows y macOS**, y compara los benchmarks con una
línea base. Ver [`CONTRIBUTING.md`](CONTRIBUTING.md).
Resultados de rendimiento (presupuestos, antes y después, pendientes): [`docs/perf/RESULTS.md`](docs/perf/RESULTS.md).

---

## Licencia

[MIT](LICENSE) © Renzo Ramos
