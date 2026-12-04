# precios-modelos Specification

## Purpose
Calcula el coste en USD de cada llamada a partir de los tokens guardados y del precio vigente del modelo en la fecha de la llamada, sin necesidad de reimportar si cambian los precios.

## Requirements

### Requirement: Coste por llamada
El coste de una llamada SHALL ser `(input × p.input + output × p.output + cache_read × p.cache_read + cache_write × p.cache_write) / 1 000 000`, usando el precio del modelo con `valid_from` más reciente no posterior a la llamada.

#### Scenario: Llamada con precio conocido
- **WHEN** un modelo cuesta 3 USD de entrada y 15 USD de salida por millón, y una llamada usa 1 000 000 de entrada y 100 000 de salida
- **THEN** su coste es 4,5 USD

### Requirement: Precios iniciales
La app SHALL incluir una tabla de precios de los modelos Claude, OpenAI y Gemini habituales, que se carga en la base si no hay precios.

#### Scenario: Base recién creada
- **WHEN** se crea la base
- **THEN** la tabla de precios contiene al menos los modelos Claude actuales

### Requirement: Modelo sin precio
Una llamada cuyo modelo no tenga precio SHALL contarse en llamadas y tokens con coste 0, y el modelo MUST poder identificarse como "sin precio".

#### Scenario: Modelo desconocido
- **WHEN** se importa una llamada del modelo `modelo-inventado`
- **THEN** aparece en el recuento de llamadas con coste 0

### Requirement: Recalcular sin reimportar
Cambiar la tabla de precios SHALL cambiar los costes mostrados sin volver a leer los logs.

#### Scenario: Actualización de precios
- **WHEN** se añade un precio nuevo con `valid_from` anterior a las llamadas
- **THEN** el resumen refleja el nuevo coste en la siguiente consulta

### Requirement: Coste reportado por el agente
Si una llamada trae un coste reportado por el agente y su modelo no tiene precio en la tabla, el sistema SHALL usar ese coste y MUST NOT marcar el modelo como "sin precio".

#### Scenario: Modelo solo conocido por OpenCode
- **WHEN** una llamada del modelo `big-pickle` trae coste reportado 0,0123 USD y no hay precio en la tabla
- **THEN** su coste es 0,0123 USD y el modelo no aparece como "sin precio"

### Requirement: Precios del usuario
El usuario SHALL poder fijar el precio de un modelo (entrada, salida, lectura de caché y escritura de caché a 5 min y 1 h, en USD por millón de tokens). Un precio del usuario MUST sustituir al precio por defecto de ese modelo para todas las fechas, MUST persistir en `settings.json` y SHALL aplicarse tanto en la app como en el servidor MCP. Los valores MUST ser números finitos mayores o iguales que 0.

#### Scenario: Completar un modelo sin precio
- **WHEN** el modelo `kimi-k2` no tiene precio y el usuario le pone 1 USD de entrada por millón
- **THEN** sus llamadas pasan a tener coste sin releer los logs y el modelo deja de aparecer como "sin precio"

#### Scenario: Restablecer
- **WHEN** el usuario restablece un modelo con precio por defecto que había editado
- **THEN** vuelve a usarse el precio por defecto

#### Scenario: Valor inválido
- **WHEN** el usuario introduce un precio negativo
- **THEN** no se guarda y se mantiene el anterior

### Requirement: Listado de precios
El sistema SHALL listar los modelos usados en el filtro activo, con sus llamadas, coste y el origen del precio: *por defecto*, *editado*, *coste del agente* (sin precio en la tabla pero con coste reportado) o *falta precio*; y además los demás modelos con precio. Los modelos sin precio MUST ir primero, fuera de los grupos por marca; el resto SHALL mostrarse agrupado por marca.

#### Scenario: Origen
- **WHEN** un modelo usado no tiene precio pero sus llamadas traen coste reportado
- **THEN** su origen es "coste del agente"

#### Scenario: Sin precio primero
- **WHEN** en el periodo hay un modelo sin precio y varios con precio
- **THEN** el modelo sin precio aparece arriba, fuera de los grupos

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
- **WHEN** el usuario pide ver los modelos con precio por defecto que no ha usado
- **THEN** cada uno aparece dentro de su grupo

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

### Requirement: Grupos de marca plegables
Cada grupo SHALL tener una cabecera con su nombre, número de modelos visibles, llamadas y coste en el periodo, y MUST poder plegarse y desplegarse. Al abrir el apartado, los grupos sin llamadas en el periodo SHALL estar plegados y los demás desplegados. Un grupo con cambios sin guardar MUST mostrarse desplegado.

#### Scenario: Cabecera
- **WHEN** el grupo *GPT* muestra dos modelos con 320 y 80 llamadas y 3,20 USD en total
- **THEN** su cabecera indica 2 modelos, 400 llamadas y 3,20 USD

#### Scenario: Marca sin uso
- **WHEN** el usuario pide ver los modelos no usados y ningún modelo de *Otros* tiene llamadas en el periodo
- **THEN** el grupo *Otros* aparece plegado

#### Scenario: Plegar
- **WHEN** el usuario pulsa la cabecera de un grupo desplegado sin cambios pendientes
- **THEN** sus filas se ocultan y la cabecera sigue visible

#### Scenario: Cambios importados
- **WHEN** se importa un JSON con el precio de un modelo de un grupo plegado
- **THEN** el grupo se muestra desplegado con la fila marcada «Sin guardar»
