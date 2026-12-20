# Funcionalidad

AgentBoard organiza toda la actividad en un panel lateral con los apartados agrupados
(*Coste*, *Trabajo*, *Herramientas* y *Configuración*) y una barra superior con los filtros:
periodo (hoy, 7, 30, 60 o 90 días, o todo), agentes, proyectos y **comparar con el periodo
anterior**. Cada apartado tiene su tabla
y su gráfico, y una vista ampliada al pulsarlo. Todo respeta los filtros activos.

## Apartados

| Apartado | Qué responde |
| --- | --- |
| **Resumen** | KPIs (coste, sesiones, cache hit, ahorro, burn rate, gasto del mes) con su variación, gasto diario por agente con la línea del periodo anterior, «Hoy en directo» y top de proyectos, modelos y actividades. |
| **Daily Activity** | Cuánto se gasta cada día. |
| **By Agent** | Qué agente se usa más y cuánto cuesta cada uno. |
| **By Project** | Coste por proyecto (y por rama al elegir un proyecto), con el *overhead* de contexto. |
| **Proyectos** | Una fila por proyecto (agrupando worktrees): agentes, ramas, modelo principal, sesiones, tiempo activo, turnos, compactaciones y coste, con búsqueda y vistas rápidas. Su detalle muestra el coste acumulado por día, actividades, modelos, ramas, latencia de herramientas y sus sesiones; cada sesión abre su propio detalle (coste acumulado con las compactaciones, turnos y latencia). |
| **By Activity** | Reparto por tipo de actividad: coding, testing, debugging, exploración, conversación, etc. |
| **By Model** | Coste, cache hit y llamadas por modelo. |
| **Git** | Cuánto cuesta en IA cada rama y cada commit de los repos locales de los proyectos: commits de la cuenta de GitHub conectada (por los emails de la cuenta; sin cuenta pide conectarla) y su media diaria, ramas activas, fusionadas (ancestro de la rama por defecto) y abandonadas (sin commits en 30 días), coste por commit y por rama fusionada, serie diaria de commits y coste, y las pull requests abiertas (de cualquier autor) de los repos de GitHub de los proyectos: título, proyecto, repo y número, autor, fecha de creación (la que filtra el periodo) y «Mergear», que la abre en GitHub. Cada una abre su detalle: estado, autor, ramas, fechas, etiquetas, descripción en Markdown, conversación y comentarios de revisión, y los archivos cambiados con su diff plegable (los muy grandes se recortan y enlazan a GitHub). |
| **Tools** | Uso y porcentaje de error por herramienta nativa. |
| **Shell Commands** | Comandos de shell más ejecutados. |
| **Skills & Agents** | Skills y subagentes invocados. |
| **MCP Servers** | Servidores MCP usados y su actividad. |
| **Agent Types** | Subagentes de todos los agentes (Claude Code, Codex, Gemini, OpenCode, Cursor, Muse Code…), por agente y tipo, con su coste. |
| **Precios y presupuestos** | Precios por modelo de solo lectura, sacados del catálogo de LiteLLM (origen: LiteLLM, snapshot, manual, models.dev, local gratis, coste del agente o falta precio), agrupados en secciones plegables (Claude, GPT, OpenCode y Otros) y ordenados por familia y versión, con los que no tienen precio arriba; estado del catálogo (en vivo, en caché o integrado, con su fecha) y botón «Actualizar precios». Presupuestos mensual, diario y por proyecto o agente con su progreso. |

## Hoy en directo

Junto al gasto diario, la portada muestra siempre lo de hoy (sea cual sea el periodo, con los
filtros de agentes y proyectos): el gasto desde las 00:00 y su variación frente a ayer hasta la
misma hora, el ritmo de la última hora, el gasto por hora y la sesión activa (o la última de
hoy) con enlace a su detalle. Se actualiza con cada relectura de los logs.

## Avisos para agentes (MCP)

La herramienta MCP `get_insights` calcula avisos sobre el filtro, del más grave al menos
(importante, aviso, información y lo que va bien), con su texto en español:

| Aviso | Salta cuando |
| --- | --- |
| Compactaciones | Hay sesiones con 3 o más compactaciones de contexto |
| Modelo caro en tareas sencillas | Opus o Fable en exploración/conversación, con ahorro estimado > 1 USD usando Sonnet 5 |
| Herramienta que falla | ≥ 20 usos y > 10 % de error |
| Servidor MCP que falla | ≥ 10 usos y > 10 % de error |
| Comando que falla | ≥ 5 errores y ≥ 5 % (sin contar auxiliares como `echo`, `cd` o `grep`) |
| Modelos sin precio | Algún modelo del periodo no tiene precio |
| Cache hit bajo | Un modelo con ≥ 100 llamadas por debajo del 70 % |
| 1-shot bajo / bueno | < 80 % o ≥ 95 %, con ≥ 20 turnos con ediciones |
| Concentración | Un proyecto con ≥ 50 % del gasto, o un modelo con ≥ 70 % |
| Sesión más cara | Supone ≥ 20 % del gasto o más de 5 USD |
| Subagentes | Suman ≥ 20 % del gasto |
| Ritmo alto | La última hora cuesta más del doble de la media por hora activa |
| Fuera de horario | ≥ 30 % del gasto antes de las 9 o desde las 19 h |
| Pico de gasto | Un día > 2× la media y > media + 2σ (con ≥ 5 días de actividad) |
| Caída del cache hit / coste por sesión al alza | Frente al periodo anterior: > 3 puntos / > 30 % |
| Agentes sin uso | Instalados pero sin llamadas en el periodo |
| Ahorro por caché | La caché ahorró más de lo que se gastó |

## Métricas destacadas

- **Cache hit** — proporción de tokens servidos desde caché sobre el total de entrada.
- **Ahorro por caché** — estimación de lo que habría costado ese contexto a precio completo.
- **Burn rate** — coste de los últimos 60 minutos, en USD/hora.
- **Proyección del mes** — gasto acumulado extrapolado a fin de mes, con aviso si supera el
  presupuesto configurado.

## Funciones de escritorio

- **En vivo.** Un vigilante de archivos relee los logs al vuelo mientras la app está abierta;
  el panel se actualiza sin recargar.
- **Bandeja del sistema.** El icono muestra en el tooltip el gasto del mes y su proyección; el
  menú tiene el gasto de hoy, «Panel de hoy», «Mostrar AgentBoard» y «Salir». El panel de hoy es
  una ventana emergente con «Hoy en directo» y los proyectos del día. Al cerrar la ventana la app
  sigue en segundo plano. En macOS, el icono de la barra de menús es una silueta que se tiñe
  según el tema claro u oscuro.
- **Avisos de presupuesto.** Notificación nativa al llegar al 80 % y al 100 % de cada
  presupuesto: mensual y por proyecto o agente (sobre la proyección del mes) y diario (sobre el
  gasto de hoy).
- **Catálogo de precios.** Los precios salen del catálogo público de LiteLLM: la app lo descarga
  en segundo plano como mucho una vez cada 24 h (o al pulsar «Actualizar precios»), lo guarda en
  `pricing-cache.json` y, sin red, usa la última caché o el catálogo integrado. Un catálogo nuevo
  recalcula los costes al momento; el servidor MCP usa la misma caché sin descargar nada.
- **Cuenta de GitHub.** <a id="cuenta-de-github"></a>En Ajustes → Cuenta de GitHub,
  «Conectar con GitHub» inicia el OAuth *Device Flow*: la app muestra un código («Copiar»,
  «Abrir GitHub» y una cuenta atrás hasta que caduca), lo escribes en
  `https://github.com/login/device` y autorizas a AgentBoard. El token se guarda en el almacén de
  credenciales del sistema (en Linux, Secret Service), nunca en `settings.json`, que solo guarda
  el login y los emails verificados de la cuenta (con los que Git reconoce tus commits).
  «Desconectar» borra el token, la identidad y la caché del perfil y ofrece «Revocar el acceso en
  GitHub». No hay campos para escribir un usuario ni un token a mano.
- **Panel de GitHub.** <a id="panel-de-github"></a>Con la cuenta conectada, el Resumen muestra su
  imagen de perfil, nombre, bio, repos públicos, seguidores, el calendario de contribuciones del
  último año (de la API GraphQL) y las rachas actual y máxima (calculadas en local). Se consulta
  como mucho una vez por hora (o al pulsar «Reintentar») y se cachea en `github-cache.json` (o
  solo en memoria con «Solo memoria»); sin red se muestra la última copia con «Sin conexión ·
  actualizado hace …». Si GitHub rechaza el token, pide volver a conectar la cuenta en Ajustes.
  Hosts consultados: `github.com` (solo para iniciar sesión), `api.github.com` y
  `avatars.githubusercontent.com` (avatar, nunca con token). El token solo viaja a
  `https://api.github.com/` y no aparece en registros, cachés ni errores.
- **Aspecto e idiomas.** Dos temas en Ajustes › Apariencia: «Gris piedra» (gris medio y
  monocromo, el de las instalaciones nuevas, con acento blanco) y «Oscuro» (casi negro, el de
  siempre). Una instalación es nueva si al abrir la app no hay `settings.json` y la carpeta de
  datos de la app no existe o está vacía (cualquier archivo en ella, como `cache.sqlite`, las
  bases antiguas `agentboard.db`/`agentburn.db`, `pricing-cache.json`, `github-cache.json` o
  `agentboard-error.log`, es de un uso anterior). Se comprueba antes de que el arranque escriba o
  borre nada en esa carpeta, y solo en una instalación nueva se guarda
  `{"theme":"piedra","accent":"#ffffff"}`, para que siga en gris piedra en los arranques
  siguientes. Quien ya usaba AgentBoard, con ajustes, con un `settings.json` dañado (se guarda
  una copia, como siempre) o solo con datos, sigue en «Oscuro» con su acento, y no se escribe
  nada al abrir la app. El cambio se
  ve al momento en la ventana y en el panel de la bandeja, y el acento se ajusta a contraste AA
  sobre los fondos del tema. Interfaz en español, inglés, portugués o francés (o el idioma del
  sistema).
- **Buscador Ctrl+K.** Salta a cualquier apartado, deja solo un proyecto o abre una sesión reciente.
- **Preferencias de avisos.** Activar o desactivar los avisos del 80 % y del 100 %, y añadir
  el gasto de hoy al tooltip de la bandeja.
- **Panel colapsable.** El panel lateral se pliega a solo iconos para ganar espacio.
- **Datos (Ajustes → Datos).** **«Solo memoria»** (desactivado por defecto) deja de guardar la
  caché y el perfil de GitHub en disco y los borra: al abrir la app se vuelven a leer todos los
  logs. Solo quedan en disco los ajustes y la copia del catálogo público de precios, sin datos
  del usuario. **«Reconstruir
  caché»** borra los datos guardados y relee todos los logs; el botón queda deshabilitado hasta
  que termina y el panel se actualiza solo. Ambas cosas se aplican sin reiniciar la app.
  **«Conservar el historial aunque se borren los logs»** (desactivado por defecto) guarda el
  gasto y las sesiones ya leídos aunque el agente borre o rote sus logs (Claude Code purga
  sesiones antiguas, se borra `~/.codex/sessions`, se elimina una sesión en OpenCode). Con la
  opción activa, el diálogo de «Reconstruir caché» avisa de que se perderá lo conservado de logs
  que ya no existen.

## De dónde salen los datos

Un agente aparece si está instalado (ejecutable en el PATH o su carpeta de configuración),
aunque todavía no tenga sesiones. La primera vez se leen todos los logs; después, la caché local
recuerda qué se leyó de cada archivo y al arrancar solo se lee lo nuevo. Cada llamada se
identifica por su `message_id`, de modo que releer nunca duplica, y si un log desaparece sus datos
dejan de contar. El texto de
los prompts y las respuestas no se guarda en ningún sitio.

El apartado **Git** lee los repos con el `git` instalado, en modo de solo consulta: solo
subcomandos de lectura (`rev-parse`, `symbolic-ref`, `for-each-ref`, `log`, `merge-base`,
`name-rev`, `config`), cada argumento por separado y sin shell, sin red, sin escribir en los
repos, sin pedir credenciales ni abrir consolas, y con 10 s como máximo por invocación. Solo se
leen las carpetas `repo_root` de los proyectos que existen como directorio; un repo que vence el
plazo o da error se omite (y se avisa) sin afectar al resto, y sin git instalado el apartado lo
indica. Las pull requests salen del remoto `origin` de cada carpeta raíz (solo los de
`github.com`, en https o ssh) y se piden a la API REST de GitHub con el token de la cuenta
conectada, o sin él si no hay cuenta (entonces solo se ven las de repos públicos).
