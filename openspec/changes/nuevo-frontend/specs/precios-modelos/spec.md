## ADDED Requirements

### Requirement: Pantalla Precios de solo lectura
Precios SHALL indicar el origen del catálogo vigente (LiteLLM, caché o integrado) con su fecha, explicar que los precios están en USD por millón de tokens y son de solo lectura, y mostrar por modelo entrada, salida, lectura de caché, escritura 5 min y 1 h, origen, llamadas y coste. MUST NOT permitir editar precios.

#### Scenario: Origen integrado
- **WHEN** el catálogo vigente es el integrado
- **THEN** la cabecera muestra «Integrado» con la fecha de generación

### Requirement: Etiquetas de origen del precio
Cada modelo SHALL mostrar su origen como «LiteLLM», «Integrado», «Manual», «models.dev», «Local (gratis)», «Coste del agente» o «Falta precio»; «Falta precio» SHALL ser la única con icono, en color de aviso.

#### Scenario: Modelo local
- **WHEN** un modelo tiene origen local
- **THEN** su etiqueta es «Local (gratis)»

### Requirement: Actualizar precios desde la pantalla
«Actualizar precios» SHALL descargar el catálogo, mostrar «Actualizando…» con el icono girando mientras dura y refrescar todas las cifras al terminar. Si falla, SHALL indicar «No se pudo conectar con el catálogo de LiteLLM. Se mantienen los precios en caché del {fecha}.» con «Reintentar».

#### Scenario: Sin conexión
- **WHEN** se pulsa «Actualizar precios» sin red
- **THEN** se muestra el aviso con la fecha de los precios vigentes y «Reintentar»

### Requirement: Modelos sin usar en Precios
Precios SHALL ofrecer «Mostrar modelos sin usar», desactivado por defecto, que añade a cada grupo los modelos del catálogo con precio y sin llamadas en el periodo.

#### Scenario: Activar
- **WHEN** se activa «Mostrar modelos sin usar»
- **THEN** aparecen modelos con 0 llamadas dentro de su grupo

### Requirement: Presupuestos en Precios
Bajo los precios SHALL mostrarse el presupuesto mensual (gastado, límite, porcentaje, proyección y margen) y el diario (gastado hoy, límite, porcentaje, proyección al cierre del día y días del mes sobre el límite), con acceso a editarlos en Ajustes; sin presupuesto, «Sin presupuesto» y «Definir en Ajustes».

#### Scenario: Días sobre el límite
- **WHEN** el presupuesto diario es $15 y este mes 3 días superaron $15
- **THEN** la tarjeta diaria indica «3 días sobre el límite este mes»
