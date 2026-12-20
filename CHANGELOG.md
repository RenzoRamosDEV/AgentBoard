# Changelog

Todos los cambios destacables de AgentBoard. El proyecto sigue [Versionado Semántico](https://semver.org/lang/es/): **Mayor** para cambios incompatibles, **Menor** para funciones nuevas compatibles y **Parche** para correcciones.

Las versiones anteriores a la 2.0.17 están descritas en las [releases de GitHub](https://github.com/RenzoRamosDEV/AgentBoard/releases).

## 2.4.0 — 2026-12-20

Menor: añade las pull requests a la pantalla Git; es compatible y no rompe nada de lo que ya funcionaba.

### Añadido
- La pantalla Git lista las pull requests abiertas (de cualquier autor) de los repos de GitHub de tus proyectos, sacados de su remoto `origin`: título, proyecto, repo y número, autor y fecha de creación. Respetan el periodo (por fecha de creación) y el filtro de proyectos, y avisan de los repos que no se pudieron consultar (por ejemplo, privados sin acceso).
- «Mergear» abre la pull request en github.com, en el navegador; la app no fusiona nada.
- Al pulsar una pull request se abre su detalle: estado, autor, ramas, fechas, etiquetas, descripción en Markdown, conversación y comentarios de revisión, y los archivos cambiados con su diff plegable (los muy grandes se recortan y enlazan a GitHub).

### Cambiado
- La pantalla Git ya no muestra las tablas «Ramas» y «Últimos commits»; los KPIs y el gráfico de commits y gasto siguen igual, y el servidor MCP sigue devolviendo ramas y últimos commits.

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
