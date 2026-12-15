## ADDED Requirements

### Requirement: Pantalla Proyectos
Proyectos SHALL listar los proyectos del filtro con nombre y ruta, agentes, ramas, modelo principal, sesiones, tiempo activo, turnos, compactaciones, herramientas y errores, subagentes, coste y último uso, con fila de totales, búsqueda por nombre o ruta y orden por cualquier columna (por defecto, coste descendente). Pulsar un proyecto SHALL abrir su detalle.

#### Scenario: Búsqueda sin coincidencias
- **WHEN** se busca «zzz»
- **THEN** se muestra «Ningún proyecto coincide con «zzz».»

#### Scenario: Abrir detalle
- **WHEN** se pulsa el nombre de atlas-api
- **THEN** se abre el detalle de atlas-api

### Requirement: Pantalla de detalle de proyecto
El detalle de proyecto SHALL mostrar ruta, rama principal y número de ramas, agentes, y los KPIs coste (con % del gasto total), sesiones (con las de subagentes), tiempo activo (con coste por hora), turnos (por sesión), compactaciones y errores de herramientas (con porcentaje); el gasto diario; el coste por actividad, por modelo y por rama; las herramientas más usadas con tasa de error resaltada por encima del 10 %; y sus sesiones paginadas y ordenables.

#### Scenario: Abrir sesión
- **WHEN** se pulsa una sesión de la tabla
- **THEN** se abre el detalle de esa sesión

## REMOVED Requirements

### Requirement: Cifras, búsqueda y vistas del listado
**Reason**: El listado se simplifica a búsqueda y orden; las cifras agregadas y las vistas rápidas no están en el nuevo diseño.
**Migration**: Ver «Pantalla Proyectos».

### Requirement: Detalle de proyecto
**Reason**: El detalle se rediseña sin latencias p50/p95 ni acierto de caché.
**Migration**: Ver «Pantalla de detalle de proyecto»; las latencias siguen en el servidor MCP.
