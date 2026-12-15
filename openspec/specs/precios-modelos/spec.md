# precios-modelos Specification

## Purpose
Calcula el coste en USD de cada llamada a partir de los tokens guardados y del precio vigente del modelo en la fecha de la llamada, sin necesidad de reimportar si cambian los precios.

## Requirements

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

### Requirement: Modelo sin precio
Una llamada cuyo modelo no tenga precio SHALL contarse en llamadas y tokens con coste 0, y el modelo MUST poder identificarse como "sin precio".

#### Scenario: Modelo desconocido
- **WHEN** se importa una llamada del modelo `modelo-inventado`
- **THEN** aparece en el recuento de llamadas con coste 0

### Requirement: Recalcular sin reimportar
Cambiar los precios efectivos por un cambio del catálogo SHALL cambiar los costes mostrados sin volver a leer los logs.

#### Scenario: Actualización de precios
- **WHEN** el catálogo se actualiza y trae un precio nuevo para un modelo usado
- **THEN** el resumen refleja el nuevo coste en la siguiente consulta

#### Scenario: Refresco sin cambios
- **GIVEN** los precios materializados coinciden con el catálogo actual
- **WHEN** el refresco forzado descarga un catálogo con los mismos precios para los modelos usados
- **THEN** no se escribe ningún precio ni se recalcula ningún coste

### Requirement: Coste reportado por el agente
Si una llamada trae un coste reportado por el agente y su modelo no tiene precio en el catálogo ni es local, el sistema SHALL usar ese coste y MUST NOT marcar el modelo como "sin precio".

#### Scenario: Modelo solo conocido por OpenCode
- **WHEN** una llamada del modelo `big-pickle` trae coste reportado 0,0123 USD y no hay precio en el catálogo
- **THEN** su coste es 0,0123 USD y el modelo no aparece como "sin precio"

#### Scenario: Modelo sin precio con coste reportado
- **GIVEN** un modelo que no resuelve en el catálogo y una llamada con coste reportado 0,42
- **WHEN** se calcula el coste
- **THEN** el coste es 0,42 USD, la llamada cuenta como con precio y el origen del modelo es «coste del agente»

#### Scenario: Modelo local con coste reportado
- **GIVEN** el modelo local `llama3.1:8b`, sin precio facturable en el catálogo, y una llamada suya con coste reportado 0,42
- **WHEN** se calcula el coste
- **THEN** el coste es 0 USD y la llamada cuenta como con precio

### Requirement: Listado de precios
El sistema SHALL listar solo los modelos usados en el filtro activo, con sus precios, llamadas, coste y origen del precio: `litellm`, `snapshot`, `manual`, `modelsdev`, `local`, coste del agente o falta precio. Los modelos sin precio MUST ir primero, fuera de los grupos por marca; el resto SHALL agruparse por marca.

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
- **WHEN** el catálogo tiene `claude-opus-4-1` y no hay llamadas suyas en el filtro
- **THEN** no aparece en el listado

#### Scenario: Origen local
- **WHEN** un modelo usado parece local (`phi-3-gguf`) y no tiene precio facturable en el catálogo
- **THEN** su origen es `local`, sus precios son 0 y aparece en su grupo de marca, no arriba con los modelos sin precio

### Requirement: Aviso de modelos sin precio
Si en el filtro activo hay modelos sin precio, la portada SHALL avisarlo con el número de modelos y un enlace al listado de precios.

#### Scenario: Aviso
- **WHEN** hay dos modelos sin precio en el periodo
- **THEN** la portada muestra «2 modelos sin precio» con enlace a Precios y presupuestos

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
- **WHEN** el catálogo tiene modelos que no se han usado en el filtro
- **THEN** no aparecen en ningún grupo

### Requirement: Orden dentro de cada marca
Dentro de cada grupo los modelos SHALL ordenarse por familia y, en cada familia, de la versión más nueva a la más vieja, comparando las versiones como números. En *Claude* las familias van Fable, Mythos, Opus, Sonnet y Haiku. En *GPT* van `gpt-…`, serie `o` y `codex-…`; a igual versión: Astra, Sol, Terra, Luna, Pro, base, Mini, Nano y el resto. En *OpenCode* y *Otros* las familias van en orden alfabético.

#### Scenario: Familias de Claude
- **WHEN** el grupo *Claude* tiene `claude-haiku-5-5`, `claude-opus-4-8`, `claude-opus-5-5` y `claude-opus-5`
- **THEN** el orden es `claude-opus-5-5`, `claude-opus-5`, `claude-opus-4-8`, `claude-haiku-5-5`

#### Scenario: Nombre antiguo de Claude
- **WHEN** el grupo *Claude* tiene `claude-3-5-haiku` y `claude-haiku-4-5`
- **THEN** `claude-haiku-4-5` va antes que `claude-3-5-haiku`

#### Scenario: Versiones de GPT
- **WHEN** el grupo *GPT* tiene `o3`, `gpt-5.4-mini`, `gpt-6-astra`, `gpt-5.4` y `gpt-6.2-sol`
- **THEN** el orden es `gpt-6.2-sol`, `gpt-6-astra`, `gpt-5.4`, `gpt-5.4-mini`, `o3`

#### Scenario: Ordenar por llamadas
- **WHEN** el usuario pulsa la cabecera «Llamadas» de un grupo
- **THEN** las filas de ese grupo se ordenan por llamadas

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

### Requirement: Grupos de marca plegables de solo lectura
Cada grupo SHALL tener una cabecera con su nombre, número de modelos visibles, llamadas y coste en el periodo, y MUST poder plegarse y desplegarse. Al abrir el apartado, los grupos sin llamadas en el periodo SHALL estar plegados y los demás desplegados.

#### Scenario: Cabecera
- **WHEN** el grupo *GPT* muestra dos modelos con 320 y 80 llamadas y 3,20 USD en total
- **THEN** su cabecera indica 2 modelos, 400 llamadas y 3,20 USD

#### Scenario: Plegar
- **WHEN** el usuario pulsa la cabecera de un grupo desplegado
- **THEN** sus filas se ocultan y la cabecera sigue visible

### Requirement: Estado y refresco del catálogo en Precios
El apartado Precios SHALL mostrar el origen de cada fila, el estado del catálogo con su fecha de actualización y un botón «Actualizar precios» que fuerza el refresco del catálogo. Si el refresco falla, la vista MUST mostrar el motivo. Todos los textos MUST estar en todos los idiomas de la interfaz.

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

### Requirement: Precios de solo lectura
El apartado Precios SHALL mostrar por cada modelo usado sus precios, su origen, llamadas y coste como texto. La vista MUST NOT permitir editar precios, añadir modelos, importar precios ni restaurar valores por defecto.

#### Scenario: Solo lectura
- **WHEN** el usuario abre Precios y presupuestos
- **THEN** los precios se muestran como texto, sin campos editables, sin «Importar JSON», sin «+ Añadir modelo» y sin «Restaurar valores por defecto»

### Requirement: Vista al cambiar el catálogo
Un cambio del catálogo vigente (de tipo o de fecha) MUST refrescar la vista Precios aunque no cambie ningún precio, sin escribir precios ni recalcular costes.

#### Scenario: Catálogo nuevo con los mismos precios
- **GIVEN** la vista Precios muestra modelos con origen `snapshot`
- **WHEN** se instala un catálogo descargado con los mismos precios para los modelos usados
- **THEN** la vista se refresca y muestra el origen `litellm` y la fecha nueva, sin escribir precios ni recalcular costes

### Requirement: Detección de modelos locales
El sistema SHALL tratar como local un modelo cuyo nombre guardado lleva una etiqueta `nombre:tag` que no empieza por `http`, o termina en `-`/`_` seguido de `bf16`, `fp16`, `gguf`, `f16`, `f32` o `q2`…`q8` con variantes `_x` opcionales, sin distinguir mayúsculas. MUST NOT tratar como local una versión de Bedrock al final (`-<n>:<n>`, `-v<n>:<n>`) ni un ARN `arn:aws:bedrock:`.

#### Scenario: Etiqueta de Ollama
- **WHEN** el modelo es `llama3.1:8b` o `qwen3.6:35b-a3b-bf16`
- **THEN** es local

#### Scenario: Huellas de cuantización y su límite
- **WHEN** el modelo es `mistral-7b-instruct-q4_k_m`, `phi-3-gguf`, `x-q8`, `x-q2` o `x_f16`
- **THEN** es local; `x-q1` y `x-q9` no lo son

#### Scenario: Bedrock, URL y modelos de pago
- **WHEN** el modelo es `anthropic.claude-haiku-4-5-20251001-v1:0`, `openai.gpt-oss-120b-1:0`, un ARN `arn:aws:bedrock:…`, `http://localhost:11434/x`, `claude-opus-5-5` o `gpt-6-astra`
- **THEN** no es local

### Requirement: Modelos locales gratuitos
Si un modelo resuelve en el catálogo a un precio facturable (entrada o salida > 0), el sistema SHALL usar ese precio. Si no y el modelo es local, SHALL materializarlo con todas las tarifas a 0 y sin tramo, con origen `local`: coste y ahorro por caché 0, con precio, sin usar el coste reportado y sin contar como modelo sin precio.

#### Scenario: Local sin precio en el catálogo
- **WHEN** se usan `llama3.1:8b` y `phi-3-gguf` y no tienen precio facturable en el catálogo
- **THEN** su coste es 0, cuentan como con precio y su origen es `local`

#### Scenario: Etiqueta con precio en el catálogo
- **WHEN** `q:thinking` resuelve en el catálogo a un precio facturable
- **THEN** se usa ese precio y su origen es el del catálogo, no `local`

#### Scenario: Modelo desconocido sin huellas
- **WHEN** un modelo sin `:` ni sufijo de cuantización no resuelve en el catálogo
- **THEN** sigue sin precio o con el coste del agente, como hasta ahora

#### Scenario: Mismo coste en la ingesta y en el recálculo
- **WHEN** se valora una llamada de un modelo local con lectura y escritura de caché
- **THEN** `PriceBook::cost` y `REFRESH_COSTS` dan el mismo resultado bit a bit: con precio, coste 0 y ahorro 0

### Requirement: Precios en el servidor MCP
La herramienta MCP `get_prices` SHALL devolver `{ "catalog": "cache" | "snapshot", "updatedAt": <epoch ms>, "prices": [...] }`, donde `prices` es el mismo listado que la vista Precios para el filtro pedido.

#### Scenario: Servidor sin caché
- **GIVEN** no existe `pricing-cache.json`
- **WHEN** el agente llama a `get_prices`
- **THEN** recibe `catalog: "snapshot"`, la fecha de generación del catálogo embebido y los modelos usados con su origen
