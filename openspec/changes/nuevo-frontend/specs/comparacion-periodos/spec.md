## MODIFIED Requirements

### Requirement: Variación en los KPIs
Siempre que el periodo tenga periodo anterior, el KPI Gasto total del Resumen SHALL mostrar en su línea inferior la variación relativa del gasto con signo y un decimal («+10.7%»), precedida de una flecha de 12 px hacia arriba (sube o se mantiene) o hacia abajo (baja) y seguida del periodo con el que compara: «vs ayer» con Hoy y «vs {n} días anteriores» con los periodos de N días. La variación SHALL marcarse como desfavorable (color de error) cuando sube el gasto, favorable (color de éxito) cuando baja y neutra si no cambia. Los demás KPIs no muestran variación. Sin periodo anterior, o si el gasto anterior es 0, la línea inferior SHALL decir «sin periodo anterior».

#### Scenario: Coste al alza
- **WHEN** con «30 días» el gasto pasa de 100 USD a 118 USD
- **THEN** la línea inferior de Gasto total muestra la flecha hacia arriba y «+18.0%» como desfavorable, seguido de «vs 30 días anteriores»

#### Scenario: Gasto a la baja con Hoy
- **WHEN** con «Hoy» el gasto pasa de 60 USD ayer a 50 USD hoy
- **THEN** la línea inferior muestra la flecha hacia abajo y «-16.7%» como favorable, seguido de «vs ayer»

#### Scenario: Cache hit
- **WHEN** el cache hit pasa de 97,6 % a 96,4 %
- **THEN** el KPI Acierto de caché no muestra variación y su línea inferior muestra el ahorro gracias a la caché

#### Scenario: Sin periodo anterior
- **WHEN** el periodo es «Todo» o un rango personalizado
- **THEN** ningún KPI muestra variación y la línea inferior de Gasto total dice «sin periodo anterior»

## REMOVED Requirements

### Requirement: Interruptor de comparación
**Reason**: La comparación deja de ser opcional.
**Migration**: La variación se muestra siempre que el periodo tiene periodo anterior; la preferencia guardada se ignora.

### Requirement: Línea del periodo anterior
**Reason**: El gráfico de gasto del nuevo Resumen no superpone el periodo anterior.
**Migration**: La variación del gasto total se ve en su KPI.

### Requirement: Variación por proyecto
**Reason**: El nuevo Resumen no muestra gasto por proyecto; está en Proyectos.
**Migration**: Ninguna.
