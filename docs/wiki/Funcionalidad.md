# Funcionalidad

AgentBoard organiza toda la actividad en un panel lateral con los apartados agrupados
(*Coste*, *Trabajo*, *Herramientas* y *Configuración*), plegable a solo iconos, y una barra
superior con los filtros: periodo (hoy, 7, 30, 60 o 90 días, todo o un rango de fechas propio),
agentes y proyectos (con buscador). Cada apartado tiene sus cifras, su gráfico y su tabla, y
todo respeta los filtros activos. El gasto total se compara solo con el periodo anterior de la
misma duración. La app recuerda el último apartado abierto.

## Apartados

| Apartado | Qué responde |
| --- | --- |
| **Resumen** | Tarjeta de GitHub (con la cuenta conectada), aviso de cifras parciales si hay modelos sin precio, KPIs (gasto total frente al periodo anterior, ritmo de gasto, sesiones, llamadas al modelo, tokens y acierto de caché con su ahorro), «Gasto en el tiempo» por agente, «Hoy en vivo» con la sesión activa, presupuesto del mes y reparto por agente. «Copiar resumen» lo copia en Markdown. |
| **Gasto diario** | Total del periodo, media y mediana diaria, día más caro y días sobre el presupuesto diario; coste por día por agente o por modelo con media móvil de 7 días y la línea del presupuesto, y tabla por día. |
| **Por agente** | Reparto del gasto, una tarjeta por agente (coste, llamadas, sesiones, acierto de caché y errores) y comparativa con coste por sesión y modelos usados. |
| **Proyectos** | Una fila por proyecto (agrupando worktrees): coste, agentes, sesiones, tiempo activo y modelo principal, con columnas configurables. Buscador y columnas a elegir (ramas, turnos, compactaciones, herramientas y errores, subagentes, último uso). Su detalle muestra el gasto diario, el reparto por actividad, el coste por modelo y por rama, las herramientas más usadas y sus errores, y sus sesiones; cada sesión abre su propio detalle (coste acumulado con las compactaciones marcadas, turnos con actividad, herramientas, tokens y coste, y los subagentes que lanzó). **Fusionar proyectos** junta en un proyecto principal los que en realidad son el mismo (worktrees de otras herramientas): elige el principal y los demás, con vista previa de sesiones y coste, y confirma; desde entonces todo lo suyo cuenta en el principal en todas las vistas y filtros. Las fusiones se guardan en los ajustes (los logs no se tocan) y «Separar» deshace cada una. |
| **Por actividad** | Reparto por tipo de actividad (coding, exploración, testing, debugging, delegación, conversación…) con coste, turnos, coste por turno, turnos de edición y acierto a la primera. |
| **Por modelo** | Reparto del gasto, turnos de edición y acierto a la primera por modelo, y ranking con coste, llamadas, coste por llamada y acierto de caché. |
| **Git** | Cuánto cuesta en IA cada rama y cada commit de los repos locales de los proyectos: commits de la cuenta de GitHub conectada (por los emails de la cuenta; sin cuenta pide conectarla) y su media diaria, ramas activas, fusionadas (ancestro de la rama por defecto) y abandonadas (sin commits en 30 días), coste por commit y por rama fusionada, serie diaria de commits y coste, y las pull requests abiertas (de cualquier autor) de los repos de GitHub de los proyectos: título, proyecto, repo y número, autor, fecha de creación (la que filtra el periodo) y «Mergear», que la abre en GitHub. Cada una abre su detalle: estado, autor, ramas, fechas, etiquetas, descripción en Markdown, conversación y comentarios de revisión, y los archivos cambiados con su diff plegable (los muy grandes se recortan y enlazan a GitHub). |
| **Herramientas** | Llamadas, errores y tasa de error por herramienta, con los agentes que la usan. |
| **Comandos de shell** | Comandos más ejecutados, sus errores y el coste asociado (el del turno, repartido entre sus comandos). |
| **Skills y subagentes** | Invocaciones, coste, sesiones y errores de skills y subagentes. |
| **Servidores MCP** | Llamadas, errores y coste de cada servidor MCP, y su sobrecarga de contexto: los tokens con los que arranca cada sesión por tenerlo conectado, se use o no. |
| **Tipos de agente** | Conversación principal frente a subagentes de todos los agentes (Claude Code, Codex, Gemini, OpenCode, Cursor, Muse Code…), con el coste por tipo de subagente. |
| **Precios** | Precios por modelo de solo lectura (entrada, salida, lectura de caché y escritura de caché a 5 min y a 1 h) con su origen: LiteLLM, Integrado, Manual, models.dev, Local (gratis), Gratis, Coste del agente o Falta precio. Los modelos sin precio salen arriba en «Requiere atención»; el resto, agrupado por marca (Claude y GPT primero, el resto en orden alfabético) y ocultando los modelos sin usar salvo que se pida. Estado del catálogo (LiteLLM en vivo, caché o integrado, con su fecha), botón «Actualizar precios» y el progreso de los presupuestos mensual y diario. |
| **Ajustes** | Apariencia, General (idioma), Datos y privacidad, Estado de las fuentes, Cuenta de GitHub, Presupuesto, Copia de ajustes y Acerca de, cada uno en su pestaña. |

## Hoy en vivo

Junto al gasto en el tiempo, la portada muestra siempre lo de hoy (sea cual sea el periodo, con los
filtros de agentes y proyectos): el gasto desde las 00:00 y su variación frente a ayer hasta la
misma hora, el ritmo de la última hora, el gasto por hora y la sesión activa (o la última de
hoy) con enlace a su detalle. Se actualiza con cada relectura de los logs.

## Métricas destacadas

- **Acierto de caché** — proporción de tokens servidos desde caché sobre el total de entrada.
- **Ahorro por caché** — estimación de lo que habría costado ese contexto a precio completo.
- **Ritmo de gasto** — coste de los últimos 60 minutos, en USD/hora.
- **Proyección del mes** — gasto acumulado extrapolado a fin de mes, con aviso si supera el
  presupuesto configurado.
- **Cifras parciales** — si algún modelo usado no tiene precio, los totales lo avisan y enlazan
  a Precios.

## Funciones de escritorio

- **En vivo.** Un vigilante de archivos relee los logs al vuelo mientras la app está abierta;
  el panel se actualiza sin recargar.
- **Bandeja del sistema.** El icono muestra en el tooltip el gasto del mes y su proyección; el
  menú tiene el gasto de hoy, «Panel de hoy», «Mostrar AgentBoard» y «Salir». El panel de hoy es
  una ventana emergente con «Hoy en directo» y los proyectos del día. Al cerrar la ventana la app
  sigue en segundo plano. En macOS, el icono de la barra de menús es una silueta que se tiñe
  según el tema claro u oscuro.
- **Avisos de presupuesto.** Notificación nativa al llegar al 80 % y al 100 % de cada
  presupuesto: mensual (sobre la proyección del mes) y diario (sobre el gasto de hoy), los dos en
  Ajustes → Presupuesto. Los presupuestos mensuales por proyecto o agente que traiga una copia de
  ajustes importada también avisan.
- **Catálogo de precios.** Los precios salen del catálogo público de LiteLLM: la app lo descarga
  en segundo plano como mucho una vez cada 24 h (o al pulsar «Actualizar precios»), lo guarda en
  `pricing-cache.json` y, sin red, usa la última caché. El catálogo integrado en la app (snapshot
  de LiteLLM completado con entradas manuales y con models.dev, generado con
  `npm run bundle-pricing` antes de cada release) rellena lo que falte y es el que se usa si
  nunca se ha descargado nada. Sin precio en el catálogo, los modelos locales (Ollama, LM Studio,
  GGUF) y los gratuitos (`-free`, `:free`, `big-pickle` o coste reportado 0) cuestan 0, y si el
  agente reporta el coste se usa ese. Un catálogo nuevo recalcula los costes al momento.
- **Cuenta de GitHub.** <a id="cuenta-de-github"></a>En Ajustes → Cuenta de GitHub,
  «Conectar con GitHub» inicia el OAuth *Device Flow*: la app muestra un código («Copiar»,
  «Abrir GitHub» y una cuenta atrás hasta que caduca), lo escribes en
  `https://github.com/login/device` y autorizas a AgentBoard. El token se guarda en el almacén de
  credenciales del sistema (en Linux, Secret Service), nunca en `settings.json`, que solo guarda
  el login y los emails verificados de la cuenta (con los que Git reconoce tus commits).
  «Desconectar» borra el token, la identidad y la caché del perfil y ofrece «Revocar el acceso en
  GitHub». No hay campos para escribir un usuario ni un token a mano.
- **Panel de GitHub.** <a id="panel-de-github"></a>Con la cuenta conectada, el Resumen muestra su
  imagen de perfil, nombre, bio, repos públicos, seguidores, contribuciones del año, el calendario
  de contribuciones del año en curso de enero a diciembre (de la API GraphQL) y las rachas actual
  y máxima (calculadas en local). Se consulta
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
- **Preferencias de avisos.** En Ajustes → Presupuesto: activar o desactivar el aviso del 80 % y
  añadir el gasto de hoy al tooltip de la bandeja.
- **Panel colapsable.** El panel lateral se pliega a solo iconos para ganar espacio.
- **Estado de las fuentes.** Por agente: archivos leídos, errores de lectura, carpetas ilegibles
  y si el vigilante está en marcha (sin rutas ni contenido de logs).
- **Copia de ajustes.** Exportar los ajustes a un archivo («Guardar como») o al portapapeles e
  importarlos con vista previa de lo que cambia.
- **Actualizaciones.** La app busca versiones nuevas al arrancar, cada 30 minutos y al volver a
  la ventana (como mucho una vez cada 5 minutos), avisa y se actualiza desde Ajustes → Acerca de.
- **Memoria al cerrar.** Al cerrar la ventana la app sigue en la bandeja y, si sigue cerrada un
  rato, libera la memoria de la ventana; se recrea igual al volver a abrirla.
- **Datos (Ajustes → Datos y privacidad).** **«Solo memoria»** (desactivado por defecto) deja de guardar la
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
