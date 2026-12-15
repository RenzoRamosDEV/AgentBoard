# Spec Delta

## ADDED Requirements

### Requirement: Coste precalculado con el precio del catálogo
El coste, el ahorro por caché y si una llamada tiene precio SHALL guardarse al escribir la llamada, con la misma fórmula (incluido el tramo de contexto largo) y el precio actual del modelo. Un cambio de precios del catálogo MUST recalcular solo las llamadas y agregados de los modelos afectados, sin releer los logs, antes de que la siguiente consulta lo refleje. El coste calculado al importar y el recalculado después MUST ser idénticos bit a bit.

#### Scenario: Precio nuevo en el catálogo con la app abierta
- **WHEN** el refresco del catálogo trae un precio distinto para un modelo usado
- **THEN** la siguiente consulta del Resumen muestra el coste recalculado de ese modelo sin releer los logs y los demás modelos no se recalculan

#### Scenario: Precios sin cambios al arrancar
- **WHEN** la app arranca con una caché en disco y la caché del catálogo con la que se cerró
- **THEN** no se recalcula el coste de ninguna llamada, ni al arrancar ni en el primer ciclo del refresco de fondo mientras la caché del catálogo esté vigente

#### Scenario: Precio nuevo en el catálogo al arrancar
- **WHEN** el catálogo con el que arranca la app trae un precio distinto para un modelo usado
- **THEN** el coste de las llamadas de ese modelo se recalcula con el precio nuevo y el de los demás no

#### Scenario: Mismo coste al importar y al recalcular
- **WHEN** una llamada con tramo superado se importa y después su precio se reescribe con los mismos valores y se recalcula
- **THEN** el coste guardado es exactamente el mismo número

## REMOVED Requirements

### Requirement: Coste precalculado por llamada
**Reason**: El precio deja de depender de la fecha de la llamada y desaparecen los precios del usuario y los «por defecto» de cada versión: el precio sale siempre del catálogo vigente.
**Migration**: Ver «Coste precalculado con el precio del catálogo»: misma precarga del coste al escribir y el mismo recálculo acotado a los modelos afectados, disparado por los cambios del catálogo.
