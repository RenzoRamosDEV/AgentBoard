# Changelog

Todos los cambios destacables de AgentBoard. El proyecto sigue [Versionado Semántico](https://semver.org/lang/es/): **Mayor** para cambios incompatibles, **Menor** para funciones nuevas compatibles y **Parche** para correcciones.

Las versiones anteriores a la 2.0.17 están descritas en las [releases de GitHub](https://github.com/RenzoRamosDEV/AgentBoard/releases).

## 3.0.3 — 2026-12-29

Parche: rendimiento, sin cambios visibles ni funciones nuevas.

### Mejorado
- Con un agente trabajando, la app deja de repetir trabajo con cada actualización de datos. La tarjeta de GitHub, las pull requests y la versión ya no se vuelven a pedir; el resumen de Git se relee como mucho una vez por minuto; las pantallas y gráficos solo se repintan si sus datos cambian, y los avisos de presupuesto y la bandeja calculan el gasto una vez en lugar de hasta cinco.
- Pull requests más rápidas: los repos y las partes del detalle de una PR se descargan en paralelo, el remoto de cada proyecto se recuerda y las listas sin cambios no se vuelven a descargar (ETag), lo que también ahorra cupo de la API de GitHub.
- Abrir una PR con muchos archivos es más ligero: cada diff se pinta al desplegarlo.
- Volver a una pantalla ya visitada vuelve a ser inmediato después de tener un rato abierto «Hoy en vivo».
- Pasar el ratón por los gráficos y desplazarse por tablas largas cuesta menos, y el panel de la bandeja carga menos código.

## 3.0.2 — 2026-12-28

Parche: ajustes visuales de varias pantallas sin añadir funciones.

### Corregido
- Skills: la tabla ya no se corta por la derecha a 1440 px (Skills y Subagentes van una debajo de otra) y las barras de invocaciones son grises, porque el ámbar se reserva para el dinero.
- Precios: a 1024 px la tabla cabe entera, con cabeceras de dos líneas alineadas abajo.
- Las filas de cuatro cifras se muestran 4 en fila, o 2 + 2 en ventanas estrechas, en vez de 3 + 1.
- Por modelo: las barras de «Edición y acierto» ya no desaparecen a 1024 px, empiezan todas a la misma altura y van en verde.
- Git: los títulos de eje del gráfico ya no pisan la marca superior, y el botón «Mergear» de la lista es un botón normal (sigue siendo el principal en el detalle de la PR).

## 3.0.1 — 2026-12-24

Parche: corrige el color del borde de las tarjetas sin añadir funciones.

### Corregido
- Todas las tarjetas y cajas de la app llevan ahora el borde en degradado del color de acento elegido en Ajustes → Apariencia, no solo las tarjetas de cifras: en el Resumen, la tarjeta de GitHub, «Gasto en el tiempo», «Hoy en vivo» y el presupuesto, además de los mosaicos de GitHub (Repos públicos, Seguidores, Contribuciones, Racha actual, Racha máxima), y las tarjetas equivalentes del resto de pantallas. Las tarjetas de aviso de error mantienen el borde rojo.

## 3.0.0 — 2026-12-22

Mayor: se elimina el servidor MCP `agentboard-mcp`, una interfaz pública que otros agentes podían tener registrada; quien lo usara deja de poder consultarlo. Recoge además las funciones y correcciones preparadas como 2.3.1 y 2.4.0, que no se publicaron por separado.

### Añadido
- La pantalla Git lista las pull requests abiertas (de cualquier autor) de los repos de GitHub de tus proyectos, sacados de su remoto `origin`: título, proyecto, repo y número, autor y fecha de creación. Respetan el periodo (por fecha de creación) y el filtro de proyectos, y avisan de los repos que no se pudieron consultar (por ejemplo, privados sin acceso).
- «Mergear» abre la pull request en github.com, en el navegador; la app no fusiona nada.
- Al pulsar una pull request se abre su detalle: estado, autor, ramas, fechas, etiquetas, descripción en Markdown, conversación y comentarios de revisión, y los archivos cambiados con su diff plegable (los muy grandes se recortan y enlazan a GitHub).
- «Fusionar proyectos» en Proyectos: cuando un worktree de otra herramienta (Orca, `../repo-feature`…) sale como proyecto aparte, se elige el proyecto principal y los que se le suman, con vista previa de sesiones y coste, y tras confirmar todo lo suyo (sesiones, coste, tokens, actividad, herramientas, Git) cuenta en el principal en todas las vistas, filtros y exportaciones. Las fusiones se guardan en los ajustes de AgentBoard sin tocar los logs de los agentes, y «Separar» devuelve cada proyecto tal como estaba.

### Cambiado
- La pantalla Git ya no muestra las tablas «Ramas» y «Últimos commits»; los KPIs y el gráfico de commits y gasto siguen igual.
- En Precios cada marca tiene su propio grupo (Claude, GPT, Gemini, DeepSeek, Grok, Qwen, Kimi, GLM, Mistral, Llama…), deducido del nombre del modelo aunque lleve el prefijo del proveedor (`openrouter/deepseek/…`). Las marcas que no conoce toman la primera palabra del nombre (por ejemplo, `muse-spark-1.3` va a «Muse»). Desaparecen los grupos «OpenCode» y «Otros»: el agente desde el que se usó un modelo ya no decide su grupo. Claude y GPT van primero y el resto en orden alfabético.
- «Por actividad» muestra solo la tabla «Actividades»: se quita el mapa de calor «Actividad por día» / «Actividad por semana». La pantalla ya no pide la serie diaria por actividad, así que carga algo más rápido.
- El calendario de contribuciones de la tarjeta de GitHub muestra el año en curso de enero a diciembre, con el año como título en lugar de «Último año». Los días anteriores al 1 de enero de la primera columna y los días que aún no han llegado se dejan en blanco y no se pueden seleccionar.
- «Contribuciones» suma las del año en curso hasta hoy, igual que el calendario. Las rachas no cambian: la actual sigue contando los días de diciembre anterior si viene de antes del 1 de enero.
- Todas las barras de desplazamiento (ventana, tablas, calendario de GitHub, menús y cuadros de texto) son ahora una línea fina del color de acento del tema, que solo se ve mientras se desplaza y se oculta poco después de parar. El hueco que ocupan no cambia, así que el contenido no salta al aparecer o desaparecer.
- La caché sube de versión: al abrir esta versión se vuelve a leer una vez todo el historial de logs.

### Corregido
- En el Resumen todas las tarjetas de cifras (Ritmo de gasto, Sesiones, Llamadas al modelo, Tokens, Acierto de caché…) llevan el borde de color de acento, no solo «Gasto total». El resto de tarjetas mantiene el borde gris.
- En Precios, las tablas de cada marca y la de «Requiere atención» comparten ahora los mismos anchos de columna, así Entrada, Salida, Caché, Origen, Llamadas y Coste quedan alineadas de una tabla a otra. Los nombres de modelo demasiado largos se recortan con «…» y muestran el nombre completo al pasar el ratón.

### Eliminado
- El servidor MCP `agentboard-mcp` y sus 24 herramientas (`get_summary`, `get_insights`, `get_git_overview`…). Los instaladores ya no lo incluyen y las releases dejan de publicar los binarios sueltos `AgentBoard-MCP_<versión>_<sistema>`. Si lo tenías registrado en un agente (p. ej. `claude mcp add agentboard …`), quítalo de su configuración.
- Al actualizar en Windows con el instalador `-setup.exe`, se borra el `agentboard-mcp.exe` que dejó la versión anterior (al reiniciar si estaba en uso).

La pantalla «Servidores MCP», que muestra qué servidores MCP usan tus agentes, no cambia.

## 2.3.0 — 2026-12-20

Menor: añade el diálogo «Guardar como» y reorganiza el Resumen; es compatible y no rompe nada de lo que ya funcionaba.

### Añadido
- «Descargar archivo» en Ajustes › Copia de ajustes abre el diálogo «Guardar como» para elegir carpeta y nombre (por defecto `agentboard-settings.json`). Cancelar no hace nada y guardar encima de un archivo existente lo sustituye tras confirmarlo.

### Cambiado
- En pantallas grandes el contenido y la barra superior quedan centrados con el mismo ancho máximo; el buscador y «Actualizado hace…» van a la derecha de la barra.
- La tarjeta de GitHub del Resumen pasa a ir encima de las cifras, en horizontal (perfil, estadísticas y actividad), y muestra directamente el último año completo. Se quita el botón «Año», que ya no hacía falta.

### Corregido
- El cuadro para pegar ajustes al importar ya no se sale del panel al agrandarlo.

## 2.2.0 — 2026-12-19

Menor: añade una función nueva compatible; no rompe nada de lo que ya funcionaba.

### Añadido
- Con la app abierta se buscan actualizaciones cada 30 minutos y al volver a la ventana (como mucho una vez cada 5 minutos), así el aviso «Versión … disponible» aparece sin tener que cerrar y abrir AgentBoard. La búsqueda es silenciosa: el aviso y Ajustes no parpadean, un fallo de red no borra lo que ya se mostraba y «Más tarde» se respeta mientras no salga una versión más nueva.

## 2.1.1 — 2026-12-19

Parche: corrige una pérdida de rendimiento sin añadir funciones.

### Corregido
- La lectura de las sesiones vuelve a ser tan rápida como antes de actualizar SQLite: un archivo grande de Claude Code se procesaba entre 2 y 2,5 veces más despacio.

## 2.1.0 — 2026-12-19

Menor: cambia cómo se navega por Ajustes y sigue siendo compatible; no rompe nada de lo que ya funcionaba. Recoge además las funciones nuevas publicadas antes como parches (2.0.13–2.0.16).

### Cambiado
- Ajustes muestra cada apartado por separado: el menú de la izquierda es una lista de pestañas (también con flechas, Inicio y Fin) y solo se ve el apartado elegido. Al volver a Ajustes se abre el último usado, o el que pida un enlace (p. ej. «Presupuesto» desde el Resumen).

### Añadido (publicado en 2.0.13–2.0.16)
- Botón «Copiar resumen» en Markdown en el Resumen.
- Exportar e importar ajustes con vista previa.
- Interruptor para mostrar el gasto de hoy en la bandeja.
- «Acerca de» ofrece siempre la última versión con su fecha y el botón «Actualizar a …», aunque se pulsara «Más tarde».
- Modo arcoíris que recorre todos los colores en 20 s.

### Corregido
- Las ventanas emergentes (como «Contribuciones del último año» en el Resumen) se abren siempre por encima de todo, sin que las tarjetas de cifras se pinten encima.

## 2.0.17 — 2026-12-19

Parche: corrige un fallo visual, sin funciones nuevas.

### Corregido
- El calendario de contribuciones de GitHub vuelve a seguir el color de acento (también en modo arcoíris) y ya no se sale de su tarjeta: las celdas se ajustan al ancho y la vista «Año» se desplaza dentro de la tarjeta empezando por la semana actual.
