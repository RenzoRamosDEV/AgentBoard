## ADDED Requirements

### Requirement: Tema oscuro único con base fija
La interfaz SHALL usar un único tema oscuro con base fija: fondo `#0f0f10`; superficies `#161618`, `#1c1c1f` y `#232326`; bordes `#262629` y `#2e2e32`; textos `#ededee` (primario), `#b4b4b8` (secundario), `#9a9a9f` (etiquetas), `#848489` (solo ejes) y `#5d5d63` (vacíos). Las tarjetas SHALL separarse del fondo con la superficie `#161618`, esquinas rectas y un borde de 1 px en degradado del acento al gris, sin sombra; solo menús, tooltips y diálogos llevan sombra.

#### Scenario: Tarjeta
- **WHEN** se muestra cualquier tarjeta
- **THEN** su fondo es `#161618`, sus esquinas son rectas, su borde de 1 px es un degradado del acento (arriba a la izquierda) a `#262629` (abajo a la derecha) y no tiene sombra

#### Scenario: El borde de la tarjeta sigue al acento
- **WHEN** el usuario cambia el color de acento en Ajustes
- **THEN** el tramo de acento del borde de las tarjetas pasa al nuevo color sin recargar

#### Scenario: Sin tema claro
- **WHEN** el sistema operativo usa tema claro
- **THEN** la interfaz sigue mostrándose con la base oscura

### Requirement: Colores categóricos y semánticos fijos
Los agentes SHALL identificarse con un monograma de 2 letras sobre el color de su marca, el mismo en toda la interfaz (monogramas, repartos, series, minigráficos, leyendas y filtros): Claude Code «CC» `#d97757`, Codex «CX» `#4c8df6`, GitHub Copilot «CP» `#d96bc0`, Gemini CLI «GM» `#8e7cff`, OpenCode «OC» `#c9c9cf`, Cursor «CR» `#9fb1c7`; cualquier otro, sus 2 primeras letras sobre `#9aa3ad`. Los colores categóricos `#c9a3e6`, `#7cc4b4`, `#8fb0e8`, `#e6c27a`, `#e89a9a`, `#a8c97f`, `#9aa3ad` y `#d4a5c4` SHALL usarse para lo que no son agentes (modelos, proyectos, tipos de subagente). Los colores semánticos SHALL ser éxito `#4cc38a`, aviso `#e5b546`, error `#f07272` e info `#8fb0e8`, independientes del acento.

#### Scenario: Agente desconocido
- **WHEN** aparece un agente con id `aider`
- **THEN** se muestra con el monograma «AI» sobre `#9aa3ad`

### Requirement: Acento elegible con contraste AA
La interfaz SHALL resaltar lo importante con un único color de acento elegido por la persona. Si el color no alcanza 4.5:1 de contraste sobre `#0f0f10`, SHALL aclararse mezclándolo con blanco en pasos del 6 % (máximo 30 pasos) hasta alcanzarlo. El texto sobre el acento SHALL ser `#0f0f10` o `#ffffff`, el de mayor contraste. Fondo seleccionado, bordes, áreas y la escala de 5 niveles SHALL derivarse del acento.

#### Scenario: Acento por defecto
- **WHEN** no hay acento guardado
- **THEN** el acento es `#f2a33a` y el texto sobre él es `#0f0f10`

#### Scenario: Color con poco contraste
- **WHEN** se elige `#3b4bd8`
- **THEN** se usa un color más claro con contraste ≥ 4.5:1 sobre `#0f0f10`

#### Scenario: Color no válido
- **WHEN** el acento guardado no es un color `#RRGGBB` o `#RGB`
- **THEN** se usa `#f2a33a`

### Requirement: Acento aplicado al arrancar sin parpadeo
Al abrir la ventana principal o la de la bandeja, la interfaz SHALL aplicar primero el último acento usado en ese equipo y, al cargar los ajustes, el acento guardado en ellos, que prevalece.

#### Scenario: Acento cambiado en otro arranque
- **WHEN** el último acento usado es verde y los ajustes guardan azul
- **THEN** la ventana se pinta en verde y pasa a azul en cuanto cargan los ajustes

### Requirement: Tipografía y formato de cifras
La interfaz SHALL usar Geist para el texto y Geist Mono para rutas, ramas, modelos, comandos, hashes y monogramas, ambas incluidas en la app sin descargas. Las cifras SHALL ser tabulares. El dinero SHALL mostrarse como `$1,234.56` en todos los idiomas y los recuentos con coma de miles. Ningún texto SHALL medir menos de 12 px salvo ejes y etiquetas del calendario (11 px).

#### Scenario: Dinero en francés
- **WHEN** el idioma es francés y el coste es 1234.5 USD
- **THEN** se muestra «$1,234.50»

#### Scenario: Sin red
- **WHEN** el equipo no tiene conexión
- **THEN** las fuentes se muestran igual

### Requirement: Foco visible y movimiento reducido
Los elementos interactivos SHALL mostrar con el teclado un contorno de 2 px del acento separado 2 px. Los indicadores en vivo SHALL latir (1.8 s), los esqueletos de carga brillar (1.4 s) y el icono de actualizar precios girar (0.9 s); con la preferencia del sistema de reducir movimiento MUST NOT animarse. Los gráficos MUST NOT animar cambios de geometría al refrescarse.

#### Scenario: Movimiento reducido
- **WHEN** el sistema pide reducir el movimiento
- **THEN** ni el indicador en vivo, ni los esqueletos ni el icono de actualizar se animan

### Requirement: Barra lateral agrupada y plegable
La barra lateral SHALL mostrar el logotipo y estas entradas, en orden: *Coste* — Resumen, Gasto diario, Por agente, Por modelo; *Trabajo* — Proyectos, Por actividad, Git (con etiqueta «Nuevo»); *Herramientas* — Herramientas, Comandos de shell, Skills y subagentes, Servidores MCP, Tipos de agente; *Configuración* — Precios, Ajustes. SHALL poder plegarse a solo iconos (232 → 64 px) y recordar su estado en el equipo.

#### Scenario: Entrada activa
- **WHEN** la pantalla activa es Git
- **THEN** su entrada tiene fondo derivado del acento e icono en el color de acento

#### Scenario: Plegada
- **WHEN** se pliega la barra y se reinicia la app
- **THEN** la barra sigue plegada, solo con iconos y el nombre de cada entrada en su tooltip

### Requirement: Pie de la barra lateral
El pie de la barra lateral SHALL indicar «Local · {n} archivos» con el número de archivos de log vigilados y un candado, y el botón de plegar.

#### Scenario: Archivos vigilados
- **WHEN** se vigilan 3214 archivos
- **THEN** el pie muestra «Local · 3,214 archivos»

### Requirement: Aviso de versión en la barra lateral
Si hay una versión nueva, la barra lateral SHALL mostrar encima del pie «Versión X disponible» con «Actualizar y reiniciar» y «Más tarde», nunca como modal. Durante la instalación SHALL mostrar el progreso y después «Reiniciando…». Con la barra plegada, el aviso SHALL reducirse a un punto del acento sobre el icono de Ajustes.

#### Scenario: Más tarde
- **WHEN** se pulsa «Más tarde»
- **THEN** el aviso desaparece hasta el siguiente arranque

#### Scenario: Barra plegada
- **WHEN** hay versión nueva y la barra está plegada
- **THEN** solo se ve un punto del acento sobre el icono de Ajustes

### Requirement: Barra superior
La barra superior SHALL mostrar, en este orden: selector de periodo, filtro de agentes, filtro de proyectos, buscar y estado de actualización. No SHALL tener botón de Ajustes: a Ajustes se llega solo desde la barra lateral. Desde 1280 px de ancho SHALL caber en una fila; por debajo puede partirse en dos.

#### Scenario: Ventana de 1280 px
- **WHEN** la ventana mide 1280 px de ancho
- **THEN** todos los controles de la barra superior están en una sola fila

#### Scenario: Ajustes desde la barra lateral
- **WHEN** el usuario busca Ajustes
- **THEN** la barra superior no tiene botón de Ajustes y la entrada «Ajustes» de la barra lateral abre la pantalla de Ajustes

### Requirement: Estado de actualización de datos
La barra superior SHALL mostrar «Actualizado hace {tiempo}» con un punto gris en reposo y «Actualizando…» con un punto del acento latiendo mientras se están pidiendo datos, en un hueco de ancho fijo que no mueve los demás controles.

#### Scenario: Pidiendo datos
- **WHEN** hay una petición de datos en curso
- **THEN** el estado muestra «Actualizando…» con el punto del acento latiendo

### Requirement: Paleta de comandos
Ctrl+K (⌘K en macOS) o el botón «Buscar…» SHALL abrir desde cualquier pantalla una paleta que busca, sin distinguir mayúsculas ni acentos, entre pantallas, periodos, proyectos del filtro (con su coste) y las 10 sesiones más recientes, hasta 8 resultados por grupo. ↑↓ SHALL moverse, Intro abrir y Escape cerrar.

#### Scenario: Buscar un proyecto
- **WHEN** se escribe «atl» y existe el proyecto atlas-api
- **THEN** aparece atlas-api en «Proyectos» con su coste e Intro abre su detalle

#### Scenario: Periodo
- **WHEN** se escribe «7 dias» y se pulsa Intro
- **THEN** el periodo pasa a 7 días

#### Scenario: Sin resultados
- **WHEN** nada coincide
- **THEN** se muestra «Sin resultados. Prueba con el nombre de un proyecto o «7 días».»

### Requirement: Cabecera de pantalla
Cada pantalla SHALL mostrar un título, debajo la pregunta que responde y a la derecha el rango del periodo y el ámbito del filtro. La pantalla activa y la última abierta SHALL recordarse en el equipo; por defecto, Resumen. Los detalles de proyecto y sesión SHALL mostrar migas «Proyectos › {proyecto} › sesión {id}».

#### Scenario: Gasto diario
- **WHEN** se abre Gasto diario con 30 días
- **THEN** la cabecera muestra «Gasto diario», «¿Cuánto gasto cada día?» y el rango de fechas

### Requirement: Tablas de datos
Las tablas SHALL alinear los números a la derecha con cifras tabulares, mostrar el coste en el color de acento, resaltar la fila bajo el cursor, permitir ordenar las columnas con flecha y paginar de 25 en 25 con «{a}–{b} de {n}». Una tabla más ancha que su tarjeta SHALL desplazarse horizontalmente dentro de ella sin desbordarla.

#### Scenario: Tabla ancha
- **WHEN** la tabla de Proyectos no cabe en la ventana
- **THEN** se desplaza horizontalmente dentro de su tarjeta

### Requirement: Gráficos accesibles y coherentes
Los gráficos SHALL usar rejilla en el color de borde, ejes de 11 px, tooltips sobre `#232326`, el acento para una sola serie y colores categóricos con leyenda para varias. Las barras apiladas por agente SHALL apilarse de abajo arriba en el orden Claude Code, Codex, Copilot, Gemini CLI, OpenCode, resto; al pasar el cursor, las demás barras se atenúan y el tooltip muestra fecha, una fila por serie y el total. Cada gráfico SHALL tener una descripción accesible.

#### Scenario: Tooltip de barras
- **WHEN** se pasa el cursor por la barra de un día
- **THEN** el tooltip muestra la fecha, el coste de cada agente y el total del día en el color de acento

### Requirement: Primer arranque
Si no hay ninguna llamada leída y el primer escaneo no ha terminado, la ventana principal SHALL mostrar a pantalla completa «Leyendo tus logs…» con «Es la primera vez: tarda un poco. Los datos se quedan en este equipo.» y una barra de progreso indeterminada, hasta que termine el escaneo inicial.

#### Scenario: Fin del escaneo
- **WHEN** termina el escaneo inicial
- **THEN** se muestra el Resumen

### Requirement: Carga, vacío y error por tarjeta
Cada tarjeta SHALL mostrar esqueletos con la forma de su contenido mientras carga, un estado vacío con título y explicación si no hay datos en el periodo, y, si su consulta falla, «No se pudieron cargar estos datos», el mensaje del error y «Reintentar», que repite solo esa consulta. Las demás tarjetas MUST seguir funcionando.

#### Scenario: Error aislado
- **WHEN** falla la consulta de una tarjeta y las demás responden
- **THEN** solo esa tarjeta muestra el error con «Reintentar» y las demás muestran sus datos

#### Scenario: Hoy sin actividad
- **WHEN** el periodo es Hoy y no hay llamadas
- **THEN** el Resumen muestra «Todavía no hay actividad hoy» y «Ver los últimos 7 días», que cambia el periodo a 7 días

### Requirement: Aviso de cifras parciales
Si en el filtro hay modelos sin precio, Resumen, Gasto diario y Por modelo SHALL mostrar bajo la cabecera «Cifras parciales: el total no incluye {n} llamadas de {modelos}, que no tiene precio conocido.» con un enlace «Revisar precios» a Precios, y el KPI de gasto total SHALL marcarse con un asterisco explicado.

#### Scenario: Modelo sin precio
- **WHEN** gpt-6-luna no tiene precio y tiene 412 llamadas en el periodo
- **THEN** el aviso indica 412 llamadas de gpt-6-luna y el gasto total lleva «*»

### Requirement: KPIs del Resumen
El Resumen SHALL mostrar seis KPIs en una rejilla fija de 3 × 2, cada uno con una línea inferior (12 px, color de texto secundario): Gasto total (variación frente al periodo anterior, o «sin periodo anterior»), Ritmo de gasto («$x /h» con « /h» más pequeño; «{n} h activas»), Sesiones («{x} de media por sesión»), Llamadas al modelo («{x} de media por llamada», con tres decimales), Tokens (los de entrada con « entrada» más pequeño; «{x} de salida») y Acierto de caché («Ahorro gracias a la caché: {x}», con el importe en el color de acento). La cifra de gasto SHALL ir en el color de acento. Ninguna variación va junto a la cifra.

#### Scenario: Línea inferior
- **WHEN** se muestra el Resumen con datos
- **THEN** los seis KPIs tienen su línea inferior y solo Gasto total muestra variación

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 1024 px de ancho
- **THEN** los KPIs siguen en 3 columnas y 2 filas

### Requirement: Contenido del Resumen
Bajo los KPIs, el Resumen SHALL mostrar: «Gasto en el tiempo» como áreas apiladas por agente, sin barras (por hora con Hoy, por día en otro caso); «Hoy en vivo» y el presupuesto del mes; y el reparto por agente a todo el ancho. El Resumen SHALL NOT mostrar «Reparto por modelo», «Top proyectos» ni «Insights», ni pedir sus datos.

#### Scenario: Gasto en el tiempo como áreas apiladas
- **WHEN** se muestra el Resumen con gasto de varios agentes
- **THEN** «Gasto en el tiempo» dibuja, por agente de la leyenda y en el orden de apilado, un área de su color de marca translúcido y una línea de 1.5 px en su borde superior, con aristas rectas entre puntos y los días sin gasto a 0, y ninguna barra

#### Scenario: Tooltip de gasto en el tiempo
- **WHEN** se pasa el cursor por un día de «Gasto en el tiempo»
- **THEN** aparece una guía vertical con un punto en cada banda con gasto y el tooltip muestra la fecha, el gasto de cada agente (0 si no gastó) y el total

#### Scenario: Sin reparto por modelo, top proyectos ni insights
- **WHEN** se muestra el Resumen con datos
- **THEN** no aparecen las tarjetas «Reparto por modelo», «Top proyectos» ni «Insights» y no se piden `get_insights` ni `list_project_summaries`

### Requirement: Hoy en vivo
El Resumen SHALL mostrar «Hoy en vivo», independiente del periodo pero con los filtros de agentes y proyectos: gasto de hoy desde las 00:00 locales con el gasto del último minuto y el de los últimos 60 minutos («+{$} en el último minuto · {$}/h ahora») y, si alguna sesión tuvo llamadas en los últimos 15 minutos, una sección «Sesión activa» con esa sesión (agente, proyecto, rama, modelo, coste y duración) y «Ver sesión»; sin sesión activa esa sección no se muestra. SHALL refrescarse solo mientras la ventana está visible.

#### Scenario: Sesión activa
- **WHEN** una sesión tuvo una llamada hace 5 minutos
- **THEN** «Hoy en vivo» la muestra y «Ver sesión» abre su detalle

#### Scenario: Ventana oculta
- **WHEN** la ventana está oculta
- **THEN** «Hoy en vivo» no pide datos

### Requirement: Presupuesto del mes en el Resumen
Con presupuesto mensual, el Resumen SHALL mostrar el gasto del mes frente al límite con barra, porcentaje y proyección a fin de mes; superado el límite, la tarjeta SHALL pasar al color de error con «Has superado el presupuesto en {exceso} · proyección {proyección}». Sin presupuesto SHALL ofrecer «Definir presupuesto», que abre Ajustes.

#### Scenario: Presupuesto superado
- **WHEN** el presupuesto es $250 y el gasto del mes $262.40
- **THEN** la tarjeta está en color de error y dice «Has superado el presupuesto en $12.40»

### Requirement: Textos completos en cuatro idiomas
Todos los textos visibles SHALL estar disponibles en español, inglés, portugués y francés, y las fechas SHALL formatearse con el idioma activo. Los textos largos SHALL cortarse con elipsis mostrando el texto completo en su tooltip.

#### Scenario: Traducción ausente
- **WHEN** un texto visible no tiene traducción al portugués
- **THEN** la comprobación automática de traducciones falla

#### Scenario: Inglés
- **WHEN** el idioma es inglés
- **THEN** el Resumen se titula «Overview» con la pregunta «Everything at a glance»

### Requirement: Tamaño mínimo de la ventana
La ventana principal MUST NOT poder reducirse por debajo de 1024 × 700 px.

#### Scenario: Reducir la ventana
- **WHEN** se intenta reducir la ventana a 800 px de ancho
- **THEN** se queda en 1024 px

## REMOVED Requirements

### Requirement: Agrupación del panel lateral
**Reason**: La barra lateral se reorganiza con el nuevo diseño.
**Migration**: Ver «Barra lateral agrupada y plegable».

### Requirement: Barra de filtros
**Reason**: Los filtros se rediseñan en la barra superior sin interruptor de comparación.
**Migration**: Ver «Barra superior» y la capacidad `filtros`.

### Requirement: Indicador en vivo y exportar
**Reason**: La exportación sale de la interfaz y el indicador se rediseña.
**Migration**: Ver «Estado de actualización de datos»; la exportación sigue disponible en el backend y en el servidor MCP.

### Requirement: Portada con jerarquía
**Reason**: El Resumen se rediseña.
**Migration**: Ver «KPIs del Resumen» y «Contenido del Resumen».

### Requirement: Buscador rápido
**Reason**: Se sustituye por la paleta de comandos.
**Migration**: Ver «Paleta de comandos».

### Requirement: Detalles del panel lateral
**Reason**: La barra lateral se rediseña.
**Migration**: Ver «Barra lateral agrupada y plegable» y «Pie de la barra lateral».

### Requirement: Detalles de la portada
**Reason**: El Resumen se rediseña.
**Migration**: Ver «Contenido del Resumen», «Presupuesto del mes en el Resumen» y «Aviso de cifras parciales».

### Requirement: Consistencia de tamaños
**Reason**: El nuevo sistema visual define sus propios tamaños y radios.
**Migration**: Ver «Tema oscuro único con base fija».

### Requirement: Tarjetas ordenadas
**Reason**: La disposición de tarjetas la fija cada pantalla del nuevo diseño.
**Migration**: Ver los requisitos de cada pantalla.

### Requirement: KPIs alineados
**Reason**: Los KPIs del Resumen pasan a una rejilla fija de 3 × 2.
**Migration**: Ver «KPIs del Resumen».

### Requirement: Hoy en directo
**Reason**: Se rediseña como «Hoy en vivo».
**Migration**: Ver «Hoy en vivo».

### Requirement: Paleta de color Grafito
**Reason**: Sustituida por el tema oscuro con acento elegible.
**Migration**: Ver «Tema oscuro único con base fija» y «Acento elegible con contraste AA».

### Requirement: Legibilidad del texto atenuado
**Reason**: Los textos atenuados tienen valores fijos con contraste suficiente.
**Migration**: Ver «Tema oscuro único con base fija».

### Requirement: Tarjetas rectas con borde degradado
**Reason**: Las tarjetas pasan a tener radio y borde liso.
**Migration**: Ver «Tema oscuro único con base fija».

### Requirement: Color del borde degradado de las tarjetas
**Reason**: Ya no hay borde degradado.
**Migration**: Ninguna.

### Requirement: Líneas internas finas
**Reason**: Los separadores pasan a 1 px.
**Migration**: Ver «Tablas de datos».

### Requirement: Elementos rectos dentro de las tarjetas
**Reason**: El nuevo diseño usa radios.
**Migration**: Ver «Tema oscuro único con base fija».

### Requirement: Colores de gráficos intactos
**Reason**: Los gráficos adoptan la paleta categórica y el acento nuevos.
**Migration**: Ver «Colores categóricos y semánticos fijos» y «Gráficos accesibles y coherentes».

### Requirement: Columnas y leyendas de gráficos rectas
**Reason**: Las barras tienen radio superior de 3 px.
**Migration**: Ver «Gráficos accesibles y coherentes».

### Requirement: Esquinas rectas en elementos de interfaz
**Reason**: El nuevo diseño usa radios.
**Migration**: Ninguna.

### Requirement: Ventanas flotantes rectas
**Reason**: Menús, diálogos y tooltips tienen radio.
**Migration**: Ninguna.

### Requirement: Separación degradada del panel lateral
**Reason**: La barra lateral se separa con un borde liso.
**Migration**: Ninguna.

### Requirement: Barra de acento del elemento activo en el panel lateral
**Reason**: El elemento activo se marca con fondo derivado del acento.
**Migration**: Ver «Barra lateral agrupada y plegable».

### Requirement: Apartados traducidos
**Reason**: Se amplía a todos los textos.
**Migration**: Ver «Textos completos en cuatro idiomas».
