<div align="center">

<img src="src/assets/app-icon.png" alt="Logo de AgentBoard" width="120">

# AgentBoard

**El panel de coste y actividad de tus agentes de código, en local.**

Reúne en una sola vista qué hacen Claude Code, Codex, Copilot, Cursor, Gemini, Muse Code y OpenCode
—y cuánto cuestan— leyendo los logs que ya tienen en el ordenador. Tus datos no salen de la
máquina: la app solo pide a internet el catálogo público de precios, si hay una versión nueva y,
si conectas tu cuenta de GitHub, tu perfil y las pull requests de tus repos (ver
[Peticiones de red](#peticiones-de-red)).

**[Documentación](https://docs.portafolio-renzoramos.com/agentboard/) · [Descargar](https://github.com/RenzoRamosDEV/AgentBoard/releases/latest)**

![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-7-3178C6?logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-8-646CFF?logo=vite&logoColor=white)
![SQLite](https://img.shields.io/badge/SQLite-cach%C3%A9%20local-003B57?logo=sqlite&logoColor=white)
![CI](https://github.com/RenzoRamosDEV/AgentBoard/actions/workflows/ci.yml/badge.svg)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)

</div>

---

## Qué es

Los agentes de código generan mucha actividad —llamadas al modelo, tokens, sesiones,
herramientas, comandos— y con ella un gasto que suele quedar **repartido, opaco y encerrado en
cada herramienta**. No hay un sitio que responda de un vistazo *cuánto llevo gastado este mes*,
*qué modelo me sale más caro* o *en qué se me va el tiempo del agente*.

**AgentBoard es una aplicación de escritorio que responde justo eso.** Lee los logs que cada
agente ya deja en el ordenador, los cruza y los presenta en un panel con coste, tokens,
sesiones, actividad, herramientas, modelos, proyectos y Git.

- **Local y privado** — sin proxy, sin claves de API de los modelos, sin telemetría. Ningún dato
  de tu uso sale del equipo.
- **Solo lectura** — lee los logs que ya existen; no toca ni interfiere con el trabajo de los
  agentes ni con tus repos.
- **Caché local reconstruible** — lo leído se guarda en una caché **SQLite** en tu carpeta de
  datos, para que el arranque lea solo lo nuevo. Nunca guarda el texto de prompts ni respuestas
  y puede borrarse cuando quieras: se rehace leyendo los logs. Con **«Solo memoria»** no se
  guarda en disco nada tuyo salvo los ajustes.

## Para qué sirve

- **Controlar el gasto** — coste del día y del mes, ritmo de gasto, proyección a fin de mes y
  aviso al acercarse al presupuesto.
- **Entender el uso** — qué agente y qué modelo se usan más, con qué acierto de caché y cuántas
  ediciones salen bien a la primera.
- **Ver en qué se trabaja** — reparto por proyecto, por actividad (coding, testing,
  debugging…) y coste en IA de cada commit.
- **Detectar fricción** — qué herramientas, comandos y servidores MCP fallan más o cargan más
  contexto.

---

## El panel

<div align="center">

<img src="docs/screenshots/resumen.png" alt="Resumen de AgentBoard: tarjeta de GitHub con calendario de contribuciones, KPIs de gasto, ritmo, sesiones, llamadas, tokens y acierto de caché" width="100%">

</div>

| | |
|:---:|:---:|
| **Gasto diario** | **Por agente** |
| <img src="docs/screenshots/gasto-diario.png" alt="Gasto diario: total, media, día más caro, días sobre el presupuesto y gráfico de coste por día con media móvil" width="100%"> | <img src="docs/screenshots/por-agente.png" alt="Por agente: reparto del gasto, tarjeta por agente y comparativa" width="100%"> |
| **Por modelo** | **Proyectos** |
| <img src="docs/screenshots/por-modelo.png" alt="Por modelo: reparto del gasto, edición y acierto a la primera, ranking de modelos" width="100%"> | <img src="docs/screenshots/proyectos.png" alt="Proyectos: coste, agentes, sesiones, tiempo activo y modelo principal, con «Fusionar proyectos»" width="100%"> |
| **Git** | **Precios** |
| <img src="docs/screenshots/git.png" alt="Git: commits del periodo, ramas, coste medio por commit, commits por día frente a gasto en IA y pull requests abiertas" width="100%"> | <img src="docs/screenshots/precios.png" alt="Precios por modelo agrupados por marca, con su origen, y modelos sin precio en «Requiere atención»" width="100%"> |

<div align="center">

<img src="docs/screenshots/ajustes.png" alt="Ajustes: apartados en pestañas y tema Gris piedra u Oscuro con color de acento" width="70%">

</div>

<sub>Capturas hechas con los datos de ejemplo de `npm run dev`.</sub>

---

## Qué muestra

Un panel lateral (plegable) con los apartados agrupados, una barra superior con los filtros y,
en cada apartado, sus cifras, su gráfico y su tabla.

| Grupo | Apartado | Qué responde |
| --- | --- | --- |
| **Coste** | Resumen | Todo de un vistazo: tarjeta de GitHub (si hay cuenta conectada: perfil, repos, seguidores, contribuciones, rachas y calendario del año), gasto total frente al periodo anterior, ritmo de gasto, sesiones, llamadas, tokens y acierto de caché; «Gasto en el tiempo» por agente, «Hoy en vivo» con la sesión activa, presupuesto del mes y reparto por agente. Botón **«Copiar resumen»** en Markdown |
| | Gasto diario | ¿Cuánto gasto cada día? Total, media y mediana, día más caro, días sobre el presupuesto diario, gráfico apilado por agente o por modelo con media móvil de 7 días y la línea del presupuesto, y tabla por día. Pulsar un día filtra el resto de la pantalla por él |
| | Por agente | ¿Qué agente uso más? Reparto del gasto, una tarjeta por agente (coste, llamadas, sesiones, acierto de caché, errores) y comparativa |
| | Por modelo | ¿Uso el modelo adecuado? Reparto del gasto, turnos de edición y acierto a la primera, y ranking de modelos |
| **Trabajo** | Proyectos | ¿Qué proyecto se lleva el gasto y por qué? Coste, agentes, sesiones, tiempo activo y modelo principal (columnas configurables), con detalle de proyecto y de sesión y **Fusionar proyectos** |
| | Por actividad | ¿En qué se va el gasto? Coding, exploración, testing, debugging, delegación, conversación…, con coste por turno y acierto a la primera |
| | Git | ¿Cuánto me cuesta cada rama y cada commit? Commits del periodo, ramas activas, fusionadas y abandonadas, coste medio por commit, commits por día frente a gasto en IA y pull requests abiertas de tus repos de GitHub |
| **Herramientas** | Herramientas | Llamadas, errores y tasa de error por herramienta y agente |
| | Comandos de shell | Comandos más ejecutados, sus errores y el coste asociado del turno |
| | Skills y subagentes | Invocaciones y coste de skills y subagentes |
| | Servidores MCP | Llamadas, errores y **sobrecarga de contexto** de cada servidor (tokens con los que arranca cada sesión por tenerlo conectado) |
| | Tipos de agente | Conversación principal frente a subagentes y coste por tipo de subagente |
| **Configuración** | Precios | Precio de cada modelo, su origen y el estado del presupuesto mensual y diario |
| | Ajustes | Apariencia, general, datos y privacidad, estado de las fuentes, cuenta de GitHub, presupuesto, copia de ajustes y acerca de |

### Filtrar y moverse

- **Periodo** — hoy, 7, 30, 60 o 90 días, todo el historial o un **rango de fechas** propio.
- **Agentes y proyectos** — se detectan solos y se filtran desde la barra superior (con buscador
  de proyectos). Todos los apartados respetan el filtro.
- **Comparación automática** — el gasto total se compara con el periodo anterior de la misma
  duración (con «Hoy», con ayer). Con «Hoy», «Gasto en el tiempo» pasa a gasto por hora.
- **Buscador rápido** (`Ctrl K` / `⌘K`) — salta a un apartado, deja solo un proyecto o abre una
  sesión reciente.
- **En vivo** — un vigilante de archivos relee los logs en cuanto cambian; «Actualizado hace…»
  indica la última lectura y el panel se refresca sin recargar.
- La app recuerda el último apartado abierto.

### Proyectos y sesiones

La tabla de **Proyectos** tiene buscador y columnas a elegir (ramas, turnos, compactaciones,
herramientas y errores, subagentes, último uso…). El detalle de un proyecto reúne su gasto
diario, el reparto por actividad, el coste por modelo y por rama, las herramientas más usadas y
las que fallan, y sus sesiones. El de una sesión muestra el **coste acumulado** llamada a llamada
con las **compactaciones de contexto** marcadas, cada turno con su actividad, herramientas,
tokens y coste, y los **subagentes** que lanzó (cada uno enlaza de vuelta a su sesión principal).

Las carpetas de un mismo repo se agrupan solas (incluidos los worktrees de
`.claude/worktrees/`). Si un worktree de otra herramienta (Orca, `../repo-feature`…) sale como
proyecto aparte, **Fusionar proyectos** lo suma a un proyecto principal, con vista previa de
sesiones y coste, en todas las vistas y filtros. La fusión vive en los ajustes de
AgentBoard (los logs no se tocan) y **«Separar»** la deshace.

### Git y pull requests

Con la cuenta de GitHub conectada, **Git** cuenta tus commits en los repos locales de tus
proyectos (los de los emails verificados de la cuenta) y los cruza con el gasto en IA del mismo
día. Debajo, las **pull requests abiertas** (de cualquier autor) de los repos de GitHub de esos
proyectos, filtradas por periodo y proyecto. Cada una abre su detalle: estado, ramas, etiquetas,
descripción en Markdown, conversación, comentarios de revisión y archivos con su diff plegable.
**«Mergear»** no fusiona nada: abre la pull request en github.com.

### Precios y presupuestos

- **Precios de solo lectura** en USD por millón de tokens: entrada, salida, lectura de caché y
  escritura de caché a 5 min y a 1 h. Ver [De dónde salen los precios](#de-dónde-salen-los-precios).
- Modelos **agrupados por marca** (Claude y GPT primero; después Gemini, DeepSeek, Grok, Qwen,
  Kimi, GLM, Mistral, Llama… en orden alfabético), deducida del nombre aunque lleve prefijo de
  proveedor. Los modelos **sin precio conocido** salen arriba, en **«Requiere atención»**, y el
  resto del panel marca las cifras como **parciales**.
- **Estado del catálogo** (LiteLLM en vivo, caché o integrado, con su fecha) y botón
  **«Actualizar precios»**; un catálogo nuevo recalcula los costes al momento.
- **Presupuestos** mensual y diario en **Ajustes → Presupuesto**, con su progreso en Precios y en
  el Resumen, y **avisos nativos** al 80 % (desactivable) y al 100 %.

### Además

- **Bandeja del sistema** con el gasto del mes y su proyección al pasar el ratón (y, si quieres,
  el de hoy) y un **panel de hoy** emergente: gasto de hoy frente a ayer, gasto por horas,
  presupuesto diario y proyectos del día. Al cerrar la ventana la app sigue en la bandeja y,
  pasado un rato, libera la memoria de la ventana.
- **Dos temas**, «Gris piedra» (el de las instalaciones nuevas) y «Oscuro», con color de acento
  ajustable (o modo arcoíris) ajustado a contraste AA.
- **Idiomas**: español, inglés, portugués o francés (o el del sistema).
- **Estado de las fuentes**: por agente, última lectura, archivos leídos, errores y si el
  vigilante está en marcha, con el botón **«Volver a escanear»**. En Datos y privacidad se ven
  además las carpetas de logs detectadas.
- **Copia de ajustes**: exportar a un archivo o al portapapeles e importar con vista previa.
- **Actualizaciones**: avisa de cada versión nueva y se actualiza desde la propia app.

---

## Qué usa

| Capa | Tecnología | Por qué |
| --- | --- | --- |
| Escritorio | **Tauri 2** | Un binario nativo para Linux, Windows y macOS que usa el WebView del sistema; bandeja, notificaciones y actualizador por plugins |
| Núcleo | **Rust** | Lee y agrega los logs rápido y con seguridad de memoria |
| Base de datos | **SQLite (rusqlite)** | Caché local reconstruible (o solo en memoria), agregados diarios y consultas SQL |
| Interfaz | **React 19 + TypeScript + Vite** | Panel, tablas y gráficos hechos a medida, sin librerías de gráficos |
| En vivo | **notify** | Vigila las carpetas de logs y relee al vuelo, sin sondeo |
| Red | **reqwest + rustls** | Descarga del catálogo de precios y API de GitHub |
| Credenciales | **keyring** | Guarda el token de GitHub en el almacén del sistema |
| Especificación | **OpenSpec** | Cada cambio se describe antes de implementarse (`openspec/`) |

---

## Cómo está montado

```
┌───────────────────────────────────────────────┐      ┌──────────────────────┐
│  Interfaz (React + TS)                        │      │  Panel de la bandeja │
│  pantallas · filtro · caché de consultas      │      │  (tray.html)         │
└──────────────────────┬────────────────────────┘      └──────────┬───────────┘
        comandos Tauri │  ▲ evento data:changed                   │
                       ▼  │                                       ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  Núcleo en Rust                                                             │
│                                                                             │
│  watcher ──▶ hilo de ingesta (único escritor) ──▶ derived ──▶ notifier      │
│                 │  providers/ (un módulo por agente)                        │
│                 │  pricing/   (coste de cada llamada)                       │
│                 ▼                                                           │
│  caché SQLite ◀── ReadPool (2 lectores) ◀── queries · insights · sessions   │
│                                              snapshot · result_cache        │
│                                                                             │
│  git/    ── git instalado, solo lectura (commits de tus repos)              │
│  github/ ── OAuth Device Flow, perfil y pull requests (api.github.com)      │
│  alerts · tray · settings · project_merge                                   │
└─────────────────────────────────────────────────────────────────────────────┘
          ▲ lee (solo lectura)
   logs de los agentes en disco
```

- **Un módulo por agente** (`providers/`): detecta si el agente está instalado, sabe dónde están
  sus logs y los convierte a tipos comunes (sesiones, llamadas, turnos, usos de herramienta).
- **Ingesta incremental**: cada archivo recuerda hasta qué offset se leyó, así que releer solo
  procesa lo nuevo, y cada llamada se identifica por su `message_id` para no duplicar. Un único
  hilo escribe, por lotes; la interfaz lee por conexiones aparte, sin esperar al escritor.
- **Vigilante en vivo** (`watcher.rs`): agrupa los cambios por archivo y pide releer solo esos
  archivos. Tras cada lote, el notificador emite `data:changed` (como mucho una vez por segundo)
  y la interfaz vuelve a pedir solo lo que está mostrando.
- **Agregados y cachés**: cada llamada guarda ya su coste y su día; los agregados diarios
  (`daily_stats`, `tool_stats`) sirven los periodos de días completos, el Resumen llega en una
  sola petición (`snapshot`) y los resultados se cachean en memoria mientras no cambien los datos.
- **Caché fiel a los logs**: si un log desaparece, se sustituye o encoge, sus datos se retiran.
  Con **«Conservar el historial»** (Ajustes → Datos y privacidad, desactivado por defecto) lo ya
  leído se queda aunque el agente borre o rote sus logs; **«Reconstruir caché»** lo pierde.
- **Git y GitHub** siguen *Ports and Adapters* (`GitCli`, `GithubHttp`, `SecretStore`…) con
  adaptadores falsos para probarlos sin procesos, red ni reloj reales.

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
| Muse Code (Meta) | `~/.local/share/muse/sessions/AAAA/MM/DD/<id>/session.jsonl` y sus `subagent/*/session.jsonl` (o `$XDG_DATA_HOME/muse/sessions`); en Windows, `%USERPROFILE%\.local\share\muse\sessions` y después `%APPDATA%\muse\sessions` y `%LOCALAPPDATA%\muse\sessions` (rutas no documentadas por Meta). Si el log no trae el modelo, las llamadas quedan como `muse-code-unknown`, sin precio |
| OpenCode | `opencode.db` en su carpeta de datos: `~/.local/share/opencode/` (Linux), `~/Library/Application Support/opencode/` (macOS), `%APPDATA%\opencode\` (Windows) |

Un agente aparece si está instalado, aunque aún no tenga sesiones; sus datos salen en cuanto
existan. El texto de los prompts y las respuestas no se guarda en ningún sitio.

**Git** ejecuta el `git` instalado sobre las carpetas de los proyectos **en modo solo lectura**:
solo subcomandos de consulta (`rev-parse`, `symbolic-ref`, `for-each-ref`, `log`, `merge-base`,
`name-rev`, `config`), sin shell, sin red, sin escribir en los repos, sin pedir credenciales y
con 10 s como máximo por invocación (un repo que lo supera se omite y se avisa). Solo cuenta los
commits cuyo email de autor es uno de los verificados (o el `noreply`) de la cuenta de GitHub
conectada; sin cuenta, pide conectarla y no lanza git. Las **pull requests** salen del remoto
`origin` de cada repo (solo `github.com`, en https o ssh).

### De dónde salen los precios

El coste de cada llamada se calcula en local con el precio actual de su modelo y los tokens del
log. El precio se busca en este orden:

1. **Catálogo de LiteLLM** — el JSON público
   [`model_prices_and_context_window.json`](https://github.com/BerriAI/litellm/blob/main/model_prices_and_context_window.json).
   La app lo descarga en segundo plano si su copia tiene más de 24 h (o al pulsar «Actualizar
   precios») y lo guarda en `pricing-cache.json`. Al arrancar usa esa copia, sea cual sea su
   edad, para no recalcular; sin red sigue con ella.
2. **Catálogo integrado** — incluido en la app (`src-tauri/data/`) y generado antes de cada
   release con `npm run bundle-pricing`: un snapshot de LiteLLM completado con entradas
   **manuales** y con precios de **[models.dev](https://models.dev)** para los modelos que
   LiteLLM no trae. Rellena lo que falte en el catálogo descargado y es el que se usa si nunca se
   ha descargado nada.
3. Cada modelo se resuelve en cascada: nombre exacto, alias y prefijos de proveedor
   (`openrouter/…`, `bedrock/…`); ante varias filas, gana la del fabricante frente a la de un
   revendedor. Si el modelo tiene tramo de contexto largo, se aplica al superar su umbral.
4. **Sin precio en el catálogo**:
   - los **modelos locales** (Ollama, LM Studio, GGUF: `nombre:tag`, sufijos de cuantización)
     cuestan 0 → origen «Local (gratis)»;
   - los **gratuitos** de proveedores de pago (`-free` de OpenCode Zen, `:free` de OpenRouter,
     `big-pickle`, o un agente que reporta coste 0 en todas sus llamadas) → «Gratis»;
   - si el agente **reporta el coste** de la llamada (OpenCode), se usa ese → «Coste del agente»;
   - si no, la llamada cuenta como 0 y el modelo sale en **«Requiere atención»** → «Falta precio».

La columna **Origen** de Precios dice cuál se aplicó a cada modelo: LiteLLM, Integrado, Manual,
models.dev, Local (gratis), Gratis, Coste del agente o Falta precio. Los precios no se editan a
mano.

### La caché

| Sistema | Carpeta |
| --- | --- |
| Linux | `~/.local/share/agentboard/` (o `$XDG_DATA_HOME/agentboard/`) |
| macOS | `~/Library/Application Support/agentboard/` |
| Windows | `%APPDATA%\agentboard\` |

Dentro están `cache.sqlite` (más `-wal`, `-shm` o `-journal` mientras se usa),
`pricing-cache.json` (la copia del catálogo público de precios, sin datos tuyos) y
`github-cache.json` (perfil, calendario y avatar de la cuenta conectada). En Unix la carpeta es
`0700` y los archivos `0600`.

- **Ajustes → Datos y privacidad → «Reconstruir caché»** la borra y relee todos los logs.
- **«Solo memoria»** borra `cache.sqlite` y `github-cache.json` y deja de guardarlos (si una
  consulta los tiene abiertos, se borran al terminar o en el siguiente arranque); el catálogo de
  precios, que es público, se sigue guardando.
- Con la app cerrada, también puedes borrar esos archivos a mano.

Si la caché está dañada o es de otra versión, la app la borra y la reconstruye sola.

---

## Peticiones de red

Ninguna lleva datos de tu uso (coste, proyectos, sesiones, logs).

| Petición | Cuándo | Qué se envía |
| --- | --- | --- |
| `GET https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json` | Si la copia de precios tiene más de 24 h, o al pulsar «Actualizar precios» | Nada: GET anónimo sin cabeceras propias |
| `GET https://github.com/RenzoRamosDEV/AgentBoard/releases/latest/download/latest.json` | Al arrancar, cada 30 min con la app abierta y al volver a la ventana (como mucho cada 5 min) | Nada: comprobación de versión nueva del actualizador de Tauri |

Y solo si conectas tu cuenta en **Ajustes → Cuenta de GitHub** con **«Conectar con GitHub»**
(OAuth *Device Flow*: la app muestra un código, lo escribes en `https://github.com/login/device`
y autorizas a AgentBoard; nunca se escribe una contraseña ni un token a mano):

| Petición | Cuándo | Qué se envía |
| --- | --- | --- |
| `POST https://github.com/login/device/code` | Al pulsar «Conectar con GitHub» | El `client_id` público de la app y los permisos `read:user user:email` |
| `POST https://github.com/login/oauth/access_token` | Mientras esperas a autorizar, al ritmo que marca GitHub | El `client_id` y el código de dispositivo; nunca un secreto de cliente |
| `GET https://api.github.com/user` | Al conectar y al pedir el perfil | El token |
| `GET https://api.github.com/user/emails` | Al conectar, para saber qué commits son tuyos | El token |
| `POST https://api.github.com/graphql` | Al pedir el perfil: calendario de contribuciones | El token |
| `GET https://avatars.githubusercontent.com/…` | Tras el perfil, para la imagen (tamaño pequeño) | Solo la URL del avatar; nunca el token |
| `GET https://api.github.com/repos/{owner}/{repo}/pulls?state=open` | Al abrir Git: pull requests abiertas de cada repo de los proyectos (páginas de 100, hasta 10) | El token |
| `GET https://api.github.com/repos/{owner}/{repo}/pulls/{n}`, `…/files`, `…/comments` y `…/issues/{n}/comments` | Al abrir el detalle de una pull request | El token |

- **Cuándo.** El perfil se pide al conectar y al abrir el Resumen, como mucho una vez por hora
  salvo al pulsar «Reintentar»; las pull requests, al abrir Git, con 5 minutos de caché en
  memoria. Sin red, o con el límite de GitHub agotado, se muestra la última copia.
- **El token** se guarda en el **almacén de credenciales del sistema** (Credential Manager en
  Windows, Llavero en macOS, Secret Service en Linux) y nunca en `settings.json`, que solo guarda
  el login y los emails de la cuenta. Solo viaja a `https://api.github.com/`, no se siguen
  redirecciones y no aparece en registros, cachés ni mensajes de error.
- **En Linux** hace falta un servicio de Secret Service en marcha (GNOME Keyring o KWallet, por
  ejemplo); sin él, la conexión falla con «No se pudo acceder al almacén de credenciales del
  sistema».
- **Repos privados**: solo se ven sus pull requests si la cuenta conectada tiene acceso; si no,
  se avisa del repo que no se pudo consultar.
- **Desconectar y revocar.** **Ajustes → Cuenta de GitHub → «Desconectar»** borra el token, el
  login, los emails y la caché del perfil; **«Revocar el acceso en GitHub»** abre la página de
  GitHub donde se retira el permiso de la app.

---

## Instalación

Descarga el instalador de tu sistema desde
[**Releases**](https://github.com/RenzoRamosDEV/AgentBoard/releases/latest):

| Archivo | Qué es |
| --- | --- |
| `AgentBoard-App_<versión>_linux_…` (`.AppImage`, `.deb`, `.rpm`) | La app para Linux |
| `AgentBoard-App_<versión>_windows_…` (`.msi`, `-setup.exe`) | La app para Windows |
| `AgentBoard-App_<versión>_macos_universal.dmg` | La app para macOS (Intel y Apple Silicon) |

Después, la app avisa de cada versión nueva y se actualiza sola desde **Ajustes → Acerca de**.

> [!NOTE]
> Los binarios de Windows y macOS van sin firmar; la primera vez el sistema pedirá confirmación
> (SmartScreen / Gatekeeper).

---

## Desarrollo

Requisitos: Node.js 22.12+, Rust estable, Python 3 (genera los datos sintéticos de varios tests) y,
en Linux, WebKitGTK 4.1.

```bash
npm ci
npm run tauri dev       # app completa con recarga en caliente
npm run dev             # solo la interfaz en el navegador, con datos de ejemplo (sin Rust)
npm test                # tests del frontend (vitest)
npm run bundle-pricing  # regenera el catálogo de precios integrado (antes de una release)
```

Backend:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --workspace
```

Con `AGENTBOARD_LOG=debug` (sintaxis de `EnvFilter`) el backend escribe por stderr las trazas
del escaneo, la ingesta, las consultas y los eventos, con su duración.

Cada Pull Request comprueba formato, clippy, tipos y tests en **Linux y Windows** (macOS, a mano
o con la etiqueta `ci:macos`) y compara los benchmarks con una línea base. Ver
[`CONTRIBUTING.md`](CONTRIBUTING.md) y los resultados de rendimiento en
[`docs/perf/RESULTS.md`](docs/perf/RESULTS.md).

---

## Licencia

[MIT](LICENSE) © Renzo Ramos
