# Spec Delta

## MODIFIED Requirements

### Requirement: Coste precalculado por llamada
El coste, el ahorro por caché y si una llamada tiene precio SHALL guardarse al escribir la llamada, con la misma fórmula (incluido el tramo de contexto largo) y el precio actual del modelo. Un cambio de precios, del usuario o del catálogo, MUST recalcular solo las llamadas y agregados de los modelos afectados, sin releer los logs, antes de que la siguiente consulta lo refleje. El coste calculado al importar y el recalculado después MUST ser idénticos bit a bit.

#### Scenario: Precio editado
- **WHEN** el usuario cambia el precio de un modelo en Ajustes
- **THEN** la siguiente consulta del Resumen muestra el coste recalculado de ese modelo sin releer los logs y los demás modelos no se recalculan

#### Scenario: Precios sin cambios al arrancar
- **WHEN** la app arranca con una caché en disco y los precios efectivos son los mismos que al cerrarla
- **THEN** no se recalcula el coste de ninguna llamada

#### Scenario: Precio por defecto nuevo
- **WHEN** el catálogo se actualiza con un precio distinto para un modelo usado, en el arranque o mientras la app está abierta
- **THEN** el coste de las llamadas de ese modelo se recalcula con el precio nuevo y el de los demás no

#### Scenario: Mismo coste al importar y al recalcular
- **WHEN** una llamada con tramo superado se importa y después su precio se reescribe con los mismos valores y se recalcula
- **THEN** el coste guardado es exactamente el mismo número
