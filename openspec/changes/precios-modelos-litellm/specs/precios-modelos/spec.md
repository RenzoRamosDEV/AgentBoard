# Spec Delta

## MODIFIED Requirements

### Requirement: Coste por llamada
El coste de una llamada SHALL ser `(input × in + output × out + cache_read × cr + (cache_write − cache_write_1h) × cw + cache_write_1h × cw1h) / 1 000 000`, con los precios actuales del modelo en USD por millón, sin depender de la fecha de la llamada. El ahorro por caché SHALL ser `cache_read × (in − cr) / 1 000 000`. Los tokens de razonamiento MUST NOT sumarse aparte.

#### Scenario: Llamada con precio conocido
- **WHEN** un modelo cuesta 3 USD de entrada y 15 USD de salida por millón, y una llamada usa 1 000 000 de entrada y 100 000 de salida
- **THEN** su coste es 4,5 USD

#### Scenario: Escritura de caché a 1 hora
- **WHEN** un modelo tiene escritura a 5 min de 3,75 y a 1 h de 6,0 USD por millón, y una llamada escribe 1 000 000 tokens en caché, de ellos 400 000 a 1 h
- **THEN** la parte de escritura de su coste es 0,6 × 3,75 + 0,4 × 6,0 = 4,65 USD

#### Scenario: Llamada antigua
- **WHEN** una llamada de hace un año es de un modelo cuyo precio actual es distinto del de entonces
- **THEN** su coste se calcula con el precio actual

### Requirement: Recalcular sin reimportar
Cambiar los precios efectivos, ya sea por un precio del usuario o por un cambio del catálogo, SHALL cambiar los costes mostrados sin volver a leer los logs.

#### Scenario: Actualización de precios
- **WHEN** el catálogo se actualiza y trae un precio nuevo para un modelo usado
- **THEN** el resumen refleja el nuevo coste en la siguiente consulta

#### Scenario: Refresco sin cambios
- **GIVEN** los precios materializados coinciden con el catálogo actual
- **WHEN** el refresco forzado descarga un catálogo con los mismos precios para los modelos usados
- **THEN** no se escribe ningún precio ni se recalcula ningún coste

### Requirement: Coste reportado por el agente
Si una llamada trae un coste reportado por el agente y su modelo no tiene precio en el catálogo ni del usuario, el sistema SHALL usar ese coste y MUST NOT marcar el modelo como "sin precio".

#### Scenario: Modelo solo conocido por OpenCode
- **WHEN** una llamada del modelo `big-pickle` trae coste reportado 0,0123 USD y no hay precio en el catálogo
- **THEN** su coste es 0,0123 USD y el modelo no aparece como "sin precio"

#### Scenario: Modelo sin precio con coste reportado
- **GIVEN** un modelo que no resuelve en el catálogo y una llamada con coste reportado 0,42
- **WHEN** se calcula el coste
- **THEN** el coste es 0,42 USD, la llamada cuenta como con precio y el origen del modelo es «coste del agente»

### Requirement: Precios del usuario
El usuario SHALL poder fijar el precio de un modelo (entrada, salida, lectura de caché y escritura de caché a 5 min y 1 h, en USD por millón de tokens). Un precio del usuario MUST sustituir al precio del catálogo de ese modelo, incluido su tramo de contexto largo, MUST persistir en `settings.json` y SHALL aplicarse tanto en la app como en el servidor MCP. Los valores MUST ser números finitos mayores o iguales que 0.

#### Scenario: Completar un modelo sin precio
- **WHEN** el modelo `kimi-k2` no tiene precio y el usuario le pone 1 USD de entrada por millón
- **THEN** sus llamadas pasan a tener coste sin releer los logs y el modelo deja de aparecer como "sin precio"

#### Scenario: Restablecer
- **WHEN** el usuario restablece un modelo con precio en el catálogo que había editado
- **THEN** vuelve a usarse el precio del catálogo

#### Scenario: Valor inválido
- **WHEN** el usuario introduce un precio negativo
- **THEN** no se guarda y se mantiene el anterior

#### Scenario: Override del usuario sobre modelo con tramo
- **GIVEN** un precio del usuario para `claude-sonnet-4-5`, que en el catálogo tiene tramo a partir de 200 000 tokens
- **WHEN** se sincronizan los precios
- **THEN** el modelo usa los precios del usuario en todas sus llamadas, sin tramo, y su origen es «editado»

### Requirement: Listado de precios
El sistema SHALL listar solo los modelos usados en el filtro activo y los que tienen precio del usuario, con llamadas, coste y origen del precio: `litellm`, `snapshot`, `manual`, `modelsdev`, editado, coste del agente o falta precio. Los modelos sin precio MUST ir primero, fuera de los grupos por marca; el resto SHALL agruparse por marca.

#### Scenario: Origen
- **WHEN** un modelo usado no tiene precio pero sus llamadas traen coste reportado
- **THEN** su origen es "coste del agente"

#### Scenario: Sin precio primero
- **WHEN** en el periodo hay un modelo sin precio y varios con precio
- **THEN** el modelo sin precio aparece arriba, fuera de los grupos

#### Scenario: Origen del catálogo
- **WHEN** el catálogo vigente es el descargado y un modelo usado resuelve a una entrada suya
- **THEN** su origen es `litellm`; si resuelve a una entrada manual del relleno, `manual`

#### Scenario: Modelo del catálogo sin usar
- **WHEN** el catálogo tiene `claude-opus-4-1` y no hay llamadas suyas ni precio del usuario
- **THEN** no aparece en el listado

#### Scenario: Editado sin uso
- **WHEN** el usuario fijó un precio para `kimi-k2` y no hay llamadas suyas en el filtro
- **THEN** aparece en el listado con 0 llamadas y origen «editado»

### Requirement: Agrupación por marca en Precios
La tabla de precios SHALL agrupar los modelos con precio o coste reportado en estos grupos y en este orden: *Claude* (`claude-…`), *GPT* (modelos de OpenAI: `gpt-…`, serie `o` y `codex-…`), *OpenCode* (no son Claude ni GPT y se han usado desde el agente OpenCode en cualquier periodo) y *Otros* (el resto). Un grupo sin filas visibles MUST NOT mostrarse.

#### Scenario: Claude usado desde OpenCode
- **WHEN** `claude-sonnet-4-5` se ha usado desde OpenCode
- **THEN** aparece en el grupo *Claude*

#### Scenario: Modelo de OpenCode
- **WHEN** `big-pickle` se ha usado desde OpenCode y trae coste reportado
- **THEN** aparece en el grupo *OpenCode*

#### Scenario: El periodo no cambia el grupo
- **WHEN** `gemini-2.5-pro` solo se usó desde OpenCode fuera del periodo filtrado
- **THEN** sigue perteneciendo al grupo *OpenCode*

#### Scenario: Gemini sin uso desde OpenCode
- **WHEN** `gemini-2.5-pro` nunca se ha usado desde OpenCode
- **THEN** pertenece al grupo *Otros*

#### Scenario: Modelos sin usar
- **WHEN** el usuario tiene un precio propio para un modelo que no ha usado
- **THEN** aparece dentro de su grupo; los modelos del catálogo sin usar ni editar no aparecen en ningún grupo

### Requirement: Grupos de marca plegables
Cada grupo SHALL tener una cabecera con su nombre, número de modelos visibles, llamadas y coste en el periodo, y MUST poder plegarse y desplegarse. Al abrir el apartado, los grupos sin llamadas en el periodo SHALL estar plegados y los demás desplegados. Un grupo con cambios sin guardar MUST mostrarse desplegado.

#### Scenario: Cabecera
- **WHEN** el grupo *GPT* muestra dos modelos con 320 y 80 llamadas y 3,20 USD en total
- **THEN** su cabecera indica 2 modelos, 400 llamadas y 3,20 USD

#### Scenario: Marca sin uso
- **WHEN** el grupo *Otros* solo contiene modelos editados por el usuario sin llamadas en el periodo
- **THEN** el grupo *Otros* aparece plegado

#### Scenario: Plegar
- **WHEN** el usuario pulsa la cabecera de un grupo desplegado sin cambios pendientes
- **THEN** sus filas se ocultan y la cabecera sigue visible

#### Scenario: Cambios importados
- **WHEN** se importa un JSON con el precio de un modelo de un grupo plegado
- **THEN** el grupo se muestra desplegado con la fila marcada «Sin guardar»

## ADDED Requirements

### Requirement: Coste con tramo de contexto largo
Si el modelo tiene tramo y los tokens de prompt de la llamada (`input + cache_read + cache_write`) superan estrictamente el umbral, TODAS las tarifas de esa llamada SHALL ser las del tramo, no solo los tokens que exceden. Con el umbral alcanzado pero no superado MUST usarse la tarifa base.

#### Scenario: Umbral de tramo exacto
- **GIVEN** `claude-sonnet-4-5` con umbral 200 000
- **WHEN** una llamada tiene entrada 150 000 + lectura de caché 50 000 + escritura de caché 0 (= 200 000)
- **THEN** se usa la tarifa base; con un token más de prompt se usa la de tramo para toda la llamada

### Requirement: Precio de un modelo nuevo durante la ingesta
Cuando se importa una llamada de un modelo que aún no tiene precio materializado, el sistema SHALL resolver su precio con el catálogo vigente y guardarlo en la misma transacción que la llamada, de modo que la llamada quede con su coste calculado.

#### Scenario: Modelo nuevo durante la ingesta
- **GIVEN** no hay precio materializado para `gpt-5.6-luna` y el catálogo sí lo tiene
- **WHEN** se importa una llamada de `gpt-5.6-luna`
- **THEN** en la misma transacción se guarda su precio y la llamada queda con precio y su coste calculado

### Requirement: Estado y refresco del catálogo en Precios
El apartado Precios SHALL mostrar el origen de cada fila, el estado del catálogo con su fecha de actualización y un botón «Actualizar precios» que fuerza el refresco del catálogo. Si el refresco falla, la vista MUST mostrar el motivo. Todos los textos nuevos MUST estar en todos los idiomas de la interfaz.

#### Scenario: Refresco correcto
- **WHEN** el usuario pulsa «Actualizar precios» y la descarga es válida
- **THEN** la vista muestra la fecha nueva y los costes recalculados

#### Scenario: Refresco fallido
- **GIVEN** un catálogo `live` cargado
- **WHEN** el usuario pulsa «Actualizar precios» y la descarga recibe HTTP 503
- **THEN** la vista muestra el error y el catálogo, su fecha y los precios no cambian

#### Scenario: Textos traducidos
- **WHEN** la interfaz está en inglés, portugués o francés
- **THEN** el botón, el estado del catálogo y las etiquetas de origen se muestran traducidos

### Requirement: Precios en el servidor MCP
La herramienta MCP `get_prices` SHALL devolver `{ "catalog": "cache" | "snapshot", "updatedAt": <epoch ms>, "prices": [...] }`, donde `prices` es el mismo listado que la vista Precios para el filtro pedido.

#### Scenario: Servidor sin caché
- **GIVEN** no existe `pricing-cache.json`
- **WHEN** el agente llama a `get_prices`
- **THEN** recibe `catalog: "snapshot"`, la fecha de generación del catálogo embebido y los modelos usados y editados con su origen

## REMOVED Requirements

### Requirement: Precios iniciales
**Reason**: La tabla de precios escrita a mano se sustituye por el catálogo de LiteLLM con snapshot y relleno embebidos; ya no se cargan precios en la base al crearla.
**Migration**: Los precios salen del catálogo (ver capacidad `catalogo-precios`); los modelos de la antigua tabla que LiteLLM no trae se conservan como entradas manuales del relleno embebido.
