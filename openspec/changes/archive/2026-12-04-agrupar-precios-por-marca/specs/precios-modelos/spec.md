## MODIFIED Requirements

### Requirement: Listado de precios
El sistema SHALL listar los modelos usados en el filtro activo, con sus llamadas, coste y el origen del precio: *por defecto*, *editado*, *coste del agente* (sin precio en la tabla pero con coste reportado) o *falta precio*; y además los demás modelos con precio. Los modelos sin precio MUST ir primero, fuera de los grupos por marca; el resto SHALL mostrarse agrupado por marca.

#### Scenario: Origen
- **WHEN** un modelo usado no tiene precio pero sus llamadas traen coste reportado
- **THEN** su origen es "coste del agente"

#### Scenario: Sin precio primero
- **WHEN** en el periodo hay un modelo sin precio y varios con precio
- **THEN** el modelo sin precio aparece arriba, fuera de los grupos

## ADDED Requirements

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
