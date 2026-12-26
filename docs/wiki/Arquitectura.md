# Arquitectura — cómo se montó

AgentBoard se construyó con **Tauri 2**: un backend en **Rust** que hace todo el trabajo de
lectura y agregación, y una interfaz en **React + TypeScript + Vite**. El resultado es un único
binario nativo para Linux, Windows y macOS.

## Backend (Rust, `src-tauri/`)

- **Almacenamiento (`db.rs`).** Los datos van a una **caché SQLite reconstruible** en la carpeta
  de datos del usuario (`cache.sqlite`, en WAL, carpeta `0700` y archivos `0600` en Unix) o, con
  «Solo memoria», a una base en memoria con caché compartida. Al abrir la caché se comprueban su
  versión de esquema (`PRAGMA user_version`) y su marca; si no es válida, no abre o está dañada,
  se borra y se reconstruye leyendo los logs (no se migra). Si no se puede crear en disco, la
  sesión sigue en memoria. Un error de corrupción en ejecución pide una reconstrucción.
- **Escritor único y lectores aparte.** El hilo de ingesta (`ingest_thread.rs`) es el único que
  escribe: escaneos, sincronizaciones de precios con el catálogo y reconstrucciones, en transacciones por lote (5 000
  filas o 200 ms). Los comandos, la bandeja y los avisos leen por un conjunto de 2 conexiones de
  solo lectura (`ReadPool`): en disco no esperan al escritor ni al revés; en memoria, como mucho
  un lote o una consulta. Cada `COMMIT` sube un contador de generación de datos.
- **Columnas precalculadas y agregados (`derived.rs`).** Cada llamada guarda su coste, ahorro por
  caché y día local; cada sesión, su primera llamada. Los agregados `daily_stats` (día, sesión,
  modelo) y `tool_stats` (día, sesión, herramienta) se rehacen al final de cada lote solo para las
  claves que tocó. El Resumen y los apartados leen de ellos cuando el periodo son días locales
  completos de la zona de la caché; si no, de las llamadas, con el mismo resultado.
- **Caché de resultados (`result_cache.rs`).** Las consultas del Resumen y los apartados se
  guardan en memoria por consulta y filtro mientras no cambie la generación de datos.
- **Caché fiel a los logs.** Cada archivo leído recuerda a qué sesiones aportó; si desaparece, se
  sustituye o encoge, sus datos se retiran y esas sesiones se rehacen con sus otros archivos.
  Con «Conservar el historial» (`keepHistory`, `ingest::Retention::KeepHistory`) no se retira
  nada: un archivo desaparecido (o una sesión que falta en la base de OpenCode) deja de
  rastrearse y sus filas se quedan; uno sustituido o encogido se desvincula de sus sesiones y se
  relee de cero, y lo nuevo se suma por id sin duplicar. Desactivar la opción no borra lo
  conservado; «Reconstruir caché» sí. El hilo de ingesta recibe la política al arrancar y al
  guardar los ajustes (`IngestHandle::set_retention`).
- **Providers.** Cada agente es un módulo en `providers/` que implementa el trait `Provider`:
  detecta si el agente está instalado, dice dónde están sus logs y parsea sus registros a unos
  tipos comunes (sesiones, llamadas, turnos, usos de herramienta). Las fuentes pueden ser JSONL
  (Claude Code, Codex, Copilot, Cursor, Gemini, Muse Code) o SQLite (OpenCode).
- **Ingesta incremental.** `ingest/` recuerda por qué offset va cada archivo (también entre
  arranques, en la caché), así que releer solo procesa lo nuevo; cada llamada se identifica por su
  `message_id` para no duplicar.
- **Consultas.** `queries.rs` resuelve las cifras del panel con agregaciones SQL (por agente,
  modelo, proyecto, actividad, herramienta…), siempre respetando el filtro común. `insights.rs`
  añade lo que necesita lógica en Rust (actividad por turno con acierto a la primera, comandos
  de shell separados por tuberías, skills, servidores MCP y tipos de subagente), `sessions.rs`
  el listado y el detalle de sesiones, y `snapshot.rs` sirve el Resumen en una sola petición
  (con el periodo anterior de la comparación) dentro de una transacción de lectura.
- **Fusión de proyectos (`project_merge.rs`).** Las fusiones se guardan en los ajustes y solo
  cambian a qué grupo (`projects.repo_root`) pertenece cada carpeta en la caché; los logs no se
  tocan y «Separar» devuelve cada carpeta a su grupo.
- **Estado de las fuentes (`sources.rs`).** Por proveedor, qué dio el último escaneo completo
  (archivos leídos, errores, carpetas ilegibles) y si el vigilante está en marcha; solo guarda
  contadores y tipos de error.
- **Precios.** El módulo `pricing/` calcula coste y ahorro por caché con el precio de cada
  modelo (USD por millón de tokens). `catalog.rs` lee el catálogo de LiteLLM y resuelve cada
  modelo en cascada (nombre exacto, alias, prefijos de proveedor); `source.rs` elige el catálogo
  vigente: al arrancar, la caché `pricing-cache.json` sea cual sea su edad o, sin ella, el
  integrado, y un hilo de fondo lo descarga (`http.rs`) si la caché tiene más de 24 h o al pulsar
  «Actualizar precios». El catálogo integrado (`src-tauri/data/`) lo genera
  `npm run bundle-pricing` antes de cada release: snapshot de LiteLLM completado con entradas
  manuales y con models.dev; también rellena lo que falte en el descargado. Ante varias filas
  para un modelo gana la del fabricante frente a la de un revendedor. Sin precio facturable, un
  modelo es gratuito por su nombre (`free.rs`: `-free`, `:free`, `big-pickle`), local
  (`local.rs`: Ollama, LM Studio, GGUF) o gratuito porque el agente reporta coste 0 en todas sus
  llamadas; si no, cuenta con el coste que reporta el agente o, sin él, como 0 («Falta precio»).
  `sync_prices` materializa en `prices` solo los modelos usados, con su tramo de contexto largo,
  tocando solo las filas que cambian. Los precios no se editan a mano.
- **Git (`git.rs` y `git/`).** El apartado Git sigue *Ports and Adapters*: el puerto `GitCli`
  (`run(repo, args)`) tiene un adaptador real, `ProcessGit`, que lanza el binario `git` con
  `std::process::Command` (`-C <repo>`, sin shell ni consola, sin credenciales, solo una lista
  blanca de subcomandos de lectura y 10 s de plazo con `kill` al vencer), y un `FakeGit` para las
  pruebas. `git/repo.rs` lee cada repo (rama por defecto, ramas locales, commits del periodo y su
  rama con `name-rev` por lotes de 200, ramas fusionadas con `for-each-ref --merged`) y
  `git/report.rs` calcula en memoria los KPIs (commits, estado de las ramas con commits propios
  y coste medio por commit) y la serie diaria. `git/origins.rs` lee el remoto `origin` de cada
  carpeta raíz de los proyectos del filtro para saber de qué repo de GitHub pedir las pull
  requests. `git::overview(conn, git, filtro, emails, tz, now)` recibe la CLI, los
  emails de la cuenta de GitHub (solo cuenta esos commits; sin emails no lanza git) y el reloj, así
  que se prueba sin procesos ni repos reales. Los repos se agrupan por su carpeta raíz
  (`rev-parse --show-toplevel`). El comando no usa la caché de resultados: el estado
  de los repos cambia sin que cambie la base. En su lugar, `git/cache.rs` guarda en memoria los
  repos leídos mientras no cambien `HEAD` ni las refs (lo comprueba con metadatos de archivos,
  sin lanzar `git`), y `git/prewarm.rs` la precalienta en segundo plano tras el escaneo inicial
  y cuando aparecen proyectos nuevos.
- **GitHub (`github/`).** También *Ports and Adapters*: el puerto `GithubHttp` (`get`,
  `post_json`, `get_bytes`) tiene un adaptador real, `ReqwestGithubHttp` (8 s de plazo, sin
  redirecciones), y un `FakeGithubHttp` para las pruebas; `headers_for` decide las cabeceras por
  host y solo añade el token a `https://api.github.com/` (a `https://github.com/login/` solo
  `Accept: application/json`). `device.rs` implementa el OAuth *Device Flow* (código, sondeo con
  `slow_down`, caducidad y cancelación) sobre el puerto `LoginClock` (`clock.rs`, con espera
  cancelable); `secrets.rs` define el puerto `SecretStore`, con el adaptador `KeyringStore` (crate
  `keyring`: Credential Manager, Llavero o Secret Service) y un almacén en memoria para las
  pruebas; `identity.rs` lee el login y los emails verificados; `account.rs` conecta, consulta,
  desconecta y migra un token antiguo de `settings.json` al almacén. `parse.rs` lee el JSON REST y
  GraphQL, `calendar.rs` normaliza los días y calcula rachas,
  `avatar.rs` valida y codifica el avatar como data URL, y `cache.rs` define el puerto
  `ProfileCache` con `DiskCache` (`github-cache.json`, escritura atómica) y `MemoryCache`.
  `remote.rs` saca `owner/repo` de la URL del remoto (https, ssh o `git://`, solo `github.com`,
  con owner y nombre validados) y `pulls.rs` pide las pull requests abiertas (paginadas de 100 en
  100, hasta 10 páginas) y el detalle de una (la PR, sus comentarios, sus comentarios de revisión y
  sus archivos, con los parches recortados a 20 000 bytes), con una caché en memoria de 5 minutos
  que sirve la última copia, marcada `stale`, si GitHub no responde. El botón «Mergear» abre
  `https://github.com/{owner}/{repo}/pull/{n}` con `github_open`, que valida el destino.
  `github::profile(http, cache, cuenta, force, now)` aplica la caché de 1 h y sirve la
  copia antigua sin red, así que se prueba sin red ni reloj reales.
- **Vigilante en vivo.** `watcher.rs` usa el crate `notify` para observar las carpetas de logs.
  Descarta los eventos de solo acceso y las rutas que ningún provider reconoce (los `-wal`/`-shm`
  de una base SQLite cuentan como la base), agrupa los eventos **por archivo** (150 ms de calma,
  1 s como máximo para un log que no para de crecer) y pide al hilo de ingesta la **relectura
  dirigida** de esos archivos (`ingest::scan_paths`: misma tubería que el escaneo completo, sin
  recorrer las raíces; la limpieza de archivos borrados, rotados o truncados se aplica a ellos y a
  sus archivos relacionados). No hay sondeo: sin eventos ningún hilo se despierta. Una carpeta de
  logs que aún no existe se espera vigilando su antepasado existente más profundo; al aparecer se
  vigila entera y se leen los archivos que ya tenga. Solo una raíz que existe pero no se puede
  vigilar (p. ej. `max_user_watches`) se relee cada 30 s. Si el SO pierde eventos, escaneo
  completo.
- **Eventos a la interfaz.** Tras cada transacción con cambios, el hilo de ingesta pasa la
  generación y lo cambiado (agentes y días) al notificador (`notifier.rs`), que emite
  `data:changed { generation, agents, days }` como mucho una vez por segundo: el primero tras un
  segundo de calma sale al momento y los siguientes se agrupan. No lleva filas: la interfaz pide
  los datos que muestra. Listas vacías significan «puede haber cambiado todo» (precios, limpieza,
  reconstrucción). Con cada aviso se refrescan también la bandeja y los avisos de presupuesto.
  `ingest://done` (con sus estadísticas) queda solo para el fin del escaneo inicial y del de una
  reconstrucción, que es lo que espera «Reconstruir caché».
- **Ventanas y bandeja.** `tray.rs` y `alerts.rs` mantienen el texto de la bandeja y los avisos
  de presupuesto. Al cerrar la ventana principal se oculta y, si sigue oculta un rato,
  `main_window.rs` la destruye para liberar su WebView2 (unos 150–200 MB) mientras el backend
  sigue vivo; al volver a pedirla se recrea con su tamaño y posición. `visibility.rs` marca como
  no visible la webview oculta o minimizada para que deje de pintarse.
- **Actualizaciones.** `tauri-plugin-updater` consulta
  `https://github.com/RenzoRamosDEV/AgentBoard/releases/latest/download/latest.json` (firmado con
  minisign); la interfaz busca al arrancar, cada 30 minutos y al volver a la ventana (como mucho
  cada 5 minutos).
- **Trazas.** `telemetry.rs` configura `tracing`. Por defecto el nivel es `warn`: solo salen
  avisos y errores por stderr. Con la variable `AGENTBOARD_LOG` (sintaxis de `EnvFilter`, p. ej.
  `AGENTBOARD_LOG=debug` o `AGENTBOARD_LOG=agentboard_lib::ingest=debug`) se activan los spans
  del escaneo, la ingesta por archivo, la transacción de inserción, los comandos, las consultas
  y la emisión de `ingest://done` y `data:changed`, cada uno con su duración (`time.busy`). Un valor no válido
  se ignora (queda `warn`). Las trazas van siempre a stderr, nunca a stdout.

## Hilos y canales de la ingesta

Camino de una línea nueva en un log hasta el Resumen que pinta la interfaz. Cada flecha lleva el
canal, la llamada o el evento por el que pasa; los nodos son hilos (backend) o módulos (interfaz).

```mermaid
flowchart TD
    log["Log del agente<br/>(JSONL o SQLite)"]
    notify["notify<br/>(hilo del SO)"]
    watcher["Vigilante · watcher.rs<br/>filtro de eventos y debounce por archivo<br/>150 ms de calma, 1 s como máximo"]
    ingest["Hilo de ingesta · ingest_thread.rs<br/>escritor único: ingest::scan_paths<br/>(relectura dirigida, lotes de 5 000 filas o 200 ms)"]
    derived["derived::refresh<br/>(en la transacción de cada lote)"]
    notifier["Notificador · notifier.rs<br/>throttle: 1 aviso/s"]
    live["Interfaz · lib/live.ts<br/>setGeneration"]
    query["Caché de consultas · lib/query.ts<br/>(comando + filtro + generación)"]
    cmd["Comando get_dashboard_snapshot<br/>(caché de resultados por generación)"]
    pool["ReadPool<br/>2 conexiones de solo lectura"]
    db[("cache.sqlite<br/>WAL")]

    log -- "evento del sistema de archivos" --> notify
    notify -- "mpsc: notify::Event" --> watcher
    watcher -- "mpsc: Job::Rescan(rutas)" --> ingest
    ingest -- "INSERT por lotes" --> db
    ingest --> derived
    derived -- "Touched (agentes y días) + COMMIT" --> ingest
    ingest -- "on_change(generación, Touched) → mpsc" --> notifier
    notifier -- "evento data:changed { generation, agents, days }" --> live
    live -- "generación nueva: caduca lo cacheado" --> query
    query -- "invoke (solo las vistas montadas)" --> cmd
    cmd --> pool
    pool -- "lectura en una transacción" --> db
```

- El vigilante no sondea: sin eventos su hilo duerme. Si el SO pierde eventos, pide un escaneo
  completo (`Job::Scan`) por el mismo canal.
- El hilo de ingesta es el único que escribe; los lectores no esperan al escritor en disco
  (WAL). Cada `COMMIT` con cambios sube la generación de datos.
- `data:changed` no lleva filas: la interfaz vuelve a pedir lo que muestra. Con cada aviso se
  refrescan también la bandeja y los avisos de presupuesto.
- Cómo medir cada tramo: «Cómo perfilar» en [`CONTRIBUTING.md`](../../CONTRIBUTING.md).

## Frontend (React + TypeScript, `src/`)

- **Estructura.** `app/` monta la ventana (`App.tsx`, `Sidebar.tsx`, `Topbar.tsx`,
  `CommandPalette.tsx` para `Ctrl K`) y registra las pantallas (`screens.ts`); `lib/nav.ts`
  define los grupos del panel lateral. `screens/` tiene una carpeta por apartado (Resumen, Gasto
  diario, Por agente, Por modelo, Proyectos, Por actividad, Git, Herramientas, Comandos de shell,
  Skills y subagentes, Servidores MCP, Tipos de agente, Precios y Ajustes) más los detalles de
  proyecto, sesión y pull request. `components/` reúne tarjetas, tablas, controles y los
  gráficos, dibujados a medida sin librerías. `tray/` es el panel de la bandeja, con su propia
  página (`tray.html`).
- **Datos de ejemplo.** `npm run dev` sin Tauri usa `dev/mock.ts`, que responde a los mismos
  comandos con datos inventados.
- **Internacionalización.** `lib/i18n.ts` usa el **texto en español como clave** y diccionarios
  para inglés, portugués y francés.
- **Estilo.** Paleta neutra, tarjetas rectas con borde degradado y los colores en variables de
  `styles/tokens.css`: `:root` es el tema «Oscuro» y `:root[data-theme="piedra"]` cambia solo los
  neutros para «Gris piedra». `lib/theme.ts` marca `data-theme` antes del primer pintado con lo
  recordado en `localStorage` (`agentboard.theme`; sin él, un acento recordado indica una
  instalación de antes de los temas y se pinta «Oscuro»), y luego manda `theme` de
  `settings.json`. `lib/accent.ts` ajusta el acento a AA sobre los fondos del tema activo.
- **Caché de datos (`lib/query.ts`).** Cada consulta se guarda por comando y filtro
  (`filterKey`) con la generación de datos en la que se pidió. Los avisos `data:changed` e
  `ingest://done` y guardar los ajustes cambian la generación: solo se vuelven a pedir las
  consultas de las vistas montadas; las demás se piden al volver a mostrarse, enseñando antes el
  dato anterior. Las peticiones iguales simultáneas comparten una sola llamada, no hay recarga al
  recuperar el foco y la memoria se acota con un LRU de 64 entradas.
- **Filtro global (`lib/filterStore.ts`).** Periodo (incluido un rango propio), agentes y
  proyectos ocultos viven fuera de React; la barra superior, el panel lateral y el contenido se suscriben solo a lo
  que usan (`useSyncExternalStore`). El contenido usa el filtro diferido (`useDeferredValue`): la
  barra responde al instante y el Resumen del filtro nuevo se pide ya en el render urgente.
- **Carga por apartado y tablas largas.** Los apartados distintos del Resumen y los detalles
  se cargan con `React.lazy`; las tablas con más de 200 filas solo pintan las visibles más un margen
  (`lib/virtual.ts`).

## Especificación primero

El proyecto se desarrolla con **OpenSpec**: cada cambio se describe primero como propuesta y
especificación en `openspec/` antes de implementarse, y se archiva al completarse.

## Integración continua y distribución

- Cada Pull Request compila y prueba la app en **Linux y Windows** (matriz en GitHub Actions),
  además de comprobar formato, clippy, tipos y tests. macOS se prueba al lanzar el CI a mano o con
  la etiqueta `ci:macos`: GitHub tiene pocos runners de macOS.
- El job `bench` (solo Linux, `ubuntu-22.04`) genera el fixture sintético de 50 MB, ejecuta los
  benchmarks criterion con el perfil `bench-fast` y compara la mediana de cada uno con la línea
  base versionada `docs/perf/baseline.json` (`scripts/bench-compare.py`): falla si alguno empeora
  más de un 20 % o si falta alguno. Cada ejecución publica la línea base candidata como artefacto
  `perf-baseline` (ver «Benchmarks en CI y línea base» en `CONTRIBUTING.md`).
- Cada push a `main` (o un tag `v*`) dispara el workflow de release, que empaqueta los
  instaladores de cada sistema (`.AppImage`/`.deb`/`.rpm`, `.msi`/`.exe`, `.dmg` universal) con
  `tauri-action`. Si GitHub no tiene runner de macOS y cancela ese job, se publica con Linux y
  Windows y macOS se añade después relanzando el job (`gh run rerun <id> --failed`).
