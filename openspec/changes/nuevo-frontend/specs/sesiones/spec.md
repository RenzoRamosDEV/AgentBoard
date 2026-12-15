## ADDED Requirements

### Requirement: Pantalla de detalle de sesión
El detalle de sesión SHALL mostrar agente, proyecto, rama, modelo, inicio y fin, duración, coste, tokens de entrada y salida, acierto de caché, turnos y compactaciones; el coste acumulado con una marca en cada compactación; y los turnos paginados con hora, actividad, coste, llamadas, tokens y herramientas con su número de llamadas y los errores en color de error. Una sesión de subagente SHALL enlazar a su sesión padre.

#### Scenario: Compactaciones
- **WHEN** la sesión tuvo 3 compactaciones
- **THEN** el gráfico de coste acumulado muestra 3 marcas

#### Scenario: Sesión de subagente
- **WHEN** se abre una sesión de subagente
- **THEN** se ve «Sesión padre {id}» y al pulsarlo se abre la sesión padre

## REMOVED Requirements

### Requirement: Cifras del listado
**Reason**: El listado global de sesiones deja de tener pantalla; las sesiones se consultan en el detalle de cada proyecto, la paleta de comandos y el servidor MCP.
**Migration**: Ver «Pantalla de detalle de proyecto» en `proyectos`.

### Requirement: Búsqueda y vistas rápidas
**Reason**: El listado global de sesiones deja de tener pantalla.
**Migration**: Las sesiones recientes se buscan en la paleta de comandos.

### Requirement: Detalle de sesión
**Reason**: El detalle se rediseña sin el reparto por actividad y modelos ni la comparación tras compactar.
**Migration**: Ver «Pantalla de detalle de sesión»; esos datos siguen en el servidor MCP.

### Requirement: Latencia de herramientas
**Reason**: El nuevo diseño no muestra latencias.
**Migration**: Las latencias siguen disponibles en el servidor MCP.
