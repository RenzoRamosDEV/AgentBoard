## ADDED Requirements

### Requirement: Pantalla Gasto diario
Gasto diario SHALL mostrar los KPIs total del periodo, media diaria (con mediana), día más caro y días sobre el presupuesto diario; el gráfico «Coste por día» apilado por agente o por modelo a elección, con la media móvil de 7 días y la línea del presupuesto diario si existe; y una tabla por día con coste, sesiones, llamadas, tokens de entrada y salida y acierto de caché, de más reciente a más antiguo.

#### Scenario: Apilar por modelo
- **WHEN** se elige «Apilar por: Modelo»
- **THEN** cada barra se reparte por modelo con su leyenda

#### Scenario: Sin presupuesto diario
- **WHEN** no hay presupuesto diario
- **THEN** el KPI de días sobre el presupuesto muestra «—» y el gráfico no dibuja la línea de presupuesto

### Requirement: Filtrar la tabla por un día
Al pulsar una barra de «Coste por día», la tabla SHALL mostrar solo ese día con la indicación «Filtrado por día: {día}» y un botón para quitar el filtro.

#### Scenario: Clic en una barra
- **WHEN** se pulsa la barra del 4 de diciembre
- **THEN** la tabla muestra solo el 4 de diciembre y «Filtrado por día: 4 dic»

### Requirement: Pantalla Por agente
Por agente SHALL mostrar el reparto del gasto entre agentes en una barra segmentada con el total, una tarjeta por agente detectado (carpeta de logs, coste, «{pct} del total», minigráfico del gasto diario del agente en el periodo, llamadas, sesiones, acierto de caché y errores) y una comparativa con coste, % del total, sesiones, llamadas, coste por sesión, caché, tasa de error y los modelos de cada agente, con fila de totales. Un agente oculto por el filtro SHALL ofrecer «Incluir» y su tarjeta SHALL verse atenuada.

#### Scenario: Agente excluido
- **WHEN** Codex está oculto en el filtro de agentes
- **THEN** su tarjeta indica «Excluido por el filtro de agentes» y «Incluir» lo vuelve a mostrar

#### Scenario: Minigráfico de gasto
- **WHEN** Claude Code gastó $10, $30 y $11.90 en los tres últimos días del periodo
- **THEN** su tarjeta dibuja un área y una línea de su color con un punto por día del periodo, el máximo arriba y los días sin gasto abajo

### Requirement: Pantalla Por modelo
Por modelo SHALL mostrar el reparto del gasto (4 modelos principales y resto), el porcentaje de turnos de edición y de acierto a la primera por modelo («sin datos suficientes» si no hay), y un ranking por coste con llamadas, sesiones, coste por llamada, caché, turnos de edición y acierto a la primera. Un modelo sin precio SHALL indicar «Sin precio» y que no suma al total; uno local, «Local · gratis».

#### Scenario: Modelo local
- **WHEN** llama3.1:8b tiene origen de precio local
- **THEN** su coste aparece como «Local · gratis»

### Requirement: Pantalla Por actividad
Por actividad SHALL mostrar por actividad su coste y porcentaje, turnos, coste por turno, turnos de edición y acierto a la primera, y un mapa de calor del gasto por actividad y día (por semana con Todo o con más de 90 días) en 5 niveles del acento según la fracción del máximo: 0 → nivel 0, < 0.2 → 1, < 0.45 → 2, < 0.7 → 3 y el resto → 4.

#### Scenario: Niveles
- **WHEN** el máximo es $10 y una celda vale $5
- **THEN** la celda tiene nivel 3

### Requirement: Pantalla Herramientas
Herramientas SHALL mostrar los KPIs llamadas (con media por sesión), errores (con porcentaje), herramientas distintas y herramientas por encima del 10 % de error, y una tabla con cada herramienta, los agentes que la usan, llamadas, errores, tasa de error resaltada en color de error por encima del 10 % y una barra de llamadas correctas frente a errores.

#### Scenario: Tasa alta
- **WHEN** Bash falla en el 18 % de sus llamadas
- **THEN** su tasa aparece en color de error y cuenta en el KPI de herramientas por encima del 10 %

### Requirement: Pantalla Comandos de shell
Comandos de shell SHALL listar cada comando con llamadas, errores, tasa de error y coste asociado, con búsqueda por texto, y explicar que el coste asociado es el del turno en que se ejecutó, repartido entre los comandos de ese turno.

#### Scenario: Búsqueda sin coincidencias
- **WHEN** se busca «kubectl» y no hay ese comando
- **THEN** se muestra «Ningún comando coincide con «kubectl».»

### Requirement: Pantalla Skills y subagentes
Skills y subagentes SHALL mostrar los KPIs invocaciones de skills, coste en skills, subagentes lanzados y coste en subagentes (con su porcentaje del gasto) y dos tablas separadas, una de skills y otra de subagentes, con nombre, invocaciones, coste, sesiones y errores, ordenadas por invocaciones.

#### Scenario: Separación
- **WHEN** en el periodo se invocó la skill `pdf` y se lanzó el subagente `Explore`
- **THEN** `pdf` aparece solo en Skills y `Explore` solo en Subagentes

### Requirement: Tipo y sesiones en el desglose de skills
El desglose de skills y subagentes SHALL indicar en cada fila si es una skill o un subagente y el número de sesiones distintas en que se invocó. Una misma etiqueta usada como skill y como subagente SHALL dar dos filas. El campo SHALL ser aditivo: las demás respuestas no cambian.

#### Scenario: Sesiones
- **WHEN** la skill `pdf` se invocó 3 veces en 2 sesiones
- **THEN** su fila tiene tipo skill, 3 invocaciones y 2 sesiones

### Requirement: Pantalla Servidores MCP
Servidores MCP SHALL mostrar los KPIs llamadas MCP (con errores), coste asociado, sobrecarga de contexto media por sesión y su coste estimado, y una tabla por servidor con llamadas, errores, tasa, coste y sobrecarga que al desplegarse lista las herramientas de ese servidor con sus llamadas.

#### Scenario: Desplegar servidor
- **WHEN** se despliega el servidor `github`
- **THEN** se listan sus herramientas `mcp__github__…` con sus llamadas

### Requirement: Pantalla Tipos de agente
Tipos de agente SHALL mostrar el gasto de la conversación principal y de los subagentes con su porcentaje, el tipo de subagente más caro, una barra por agente con el tramo principal en gris y los tramos de cada tipo de subagente, y un desglose por tipo con agente, coste y porcentaje del agente. Sin subagentes SHALL indicar «Sin subagentes en el periodo».

#### Scenario: Tramo principal
- **WHEN** Claude Code gastó $100 y sus subagentes $30
- **THEN** su barra tiene un tramo gris de $70 y tramos de color por tipo que suman $30

### Requirement: Avisos del filtro para la interfaz
La app SHALL ofrecer a la interfaz los avisos del filtro activo con su tipo, severidad, parámetros y texto, los mismos que ofrece el servidor MCP.

#### Scenario: Mismos avisos
- **WHEN** se piden los avisos de un filtro desde la interfaz y desde el servidor MCP
- **THEN** ambos devuelven la misma lista en el mismo orden

## REMOVED Requirements

### Requirement: Daily Activity
**Reason**: Sustituido por la pantalla Gasto diario.
**Migration**: Ver «Pantalla Gasto diario».

### Requirement: By Project
**Reason**: El apartado desaparece de la navegación; el gasto por proyecto y por rama está en Proyectos y en su detalle.
**Migration**: Ver la capacidad `proyectos`.

### Requirement: By Model
**Reason**: Sustituido por la pantalla Por modelo.
**Migration**: Ver «Pantalla Por modelo».
