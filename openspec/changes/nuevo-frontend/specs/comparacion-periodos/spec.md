## MODIFIED Requirements

### Requirement: Variación en los KPIs
Siempre que el periodo tenga periodo anterior, los KPIs de coste, sesiones y ahorro por caché SHALL mostrar la variación relativa (%) y el cache hit la diferencia en puntos porcentuales. La variación SHALL marcarse como desfavorable cuando sube el coste o baja el cache hit o el ahorro, y como favorable en el caso contrario. Si el valor anterior es 0, SHALL mostrarse «nuevo» en lugar de un porcentaje.

#### Scenario: Coste al alza
- **WHEN** el coste pasa de 100 USD a 118 USD
- **THEN** el KPI de coste muestra «▲ 18%» como desfavorable

#### Scenario: Cache hit
- **WHEN** el cache hit pasa de 97,6 % a 96,4 %
- **THEN** el KPI muestra «▼ 1.2 pp» como desfavorable

#### Scenario: Sin periodo anterior
- **WHEN** el periodo es «Todo» o un rango personalizado
- **THEN** los KPIs no muestran variación

## REMOVED Requirements

### Requirement: Interruptor de comparación
**Reason**: La comparación deja de ser opcional.
**Migration**: La variación se muestra siempre que el periodo tiene periodo anterior; la preferencia guardada se ignora.

### Requirement: Línea del periodo anterior
**Reason**: El gráfico de gasto del nuevo Resumen no superpone el periodo anterior.
**Migration**: La variación del gasto total se ve en su KPI.

### Requirement: Variación por proyecto
**Reason**: Top proyectos del nuevo Resumen muestra proporción en lugar de variación.
**Migration**: Ninguna.
