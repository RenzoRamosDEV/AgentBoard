# catalogo-precios Specification

## Purpose

Mantiene actualizado, sin publicar versiones, el catálogo de precios de modelos del que sale el coste de cada llamada: de dónde se obtiene, cómo se valida y guarda, y cómo se asocia cada nombre de modelo registrado a su precio.

## Requirements

### Requirement: Formato único del catálogo
El catálogo en vivo, la caché, el snapshot y el relleno SHALL usar el esquema de `model_prices_and_context_window.json` de LiteLLM (objeto `{ "<clave>": { campos } }`, USD por token) y leerse con un único parser. Se leen solo `input_cost_per_token`, `output_cost_per_token`, `cache_creation_input_token_cost`, `cache_read_input_token_cost` y sus variantes `*_above_<n>k_tokens`; el resto de campos y la clave `sample_spec` MUST ignorarse.

#### Scenario: Campos ajenos
- **WHEN** una entrada trae `max_tokens`, `mode` y `supports_vision` además de sus precios
- **THEN** se carga con sus precios y los demás campos no influyen en el resultado

#### Scenario: Clave de ejemplo
- **WHEN** el JSON contiene la clave `sample_spec`
- **THEN** no aparece en el catálogo

#### Scenario: Conversión a USD por millón
- **WHEN** una entrada tiene `input_cost_per_token: 3e-6` y `output_cost_per_token: 1.5e-5`
- **THEN** su precio es 3,0 USD de entrada y 15,0 USD de salida por millón de tokens

### Requirement: Saneamiento de precios
Un precio negativo, NaN, infinito, no numérico o mayor que 1 USD por token SHALL tratarse como ausente. Una entrada sin `input_cost_per_token` ni `output_cost_per_token` válidos MUST descartarse entera sin impedir la carga del resto.

#### Scenario: Precio corrupto
- **GIVEN** una entrada con `input_cost_per_token: -1` y `output_cost_per_token: "NaN"`
- **WHEN** se parsea el catálogo
- **THEN** la entrada se descarta y el resto del catálogo se carga

#### Scenario: Límite de 1 USD por token
- **WHEN** una entrada tiene `input_cost_per_token: 1` y otra `input_cost_per_token: 1.0000001`, ambas con salida válida
- **THEN** la primera conserva su entrada a 1 000 000 USD por millón y la segunda queda sin precio de entrada

#### Scenario: Solo salida válida
- **WHEN** una entrada tiene `input_cost_per_token: "x"` y `output_cost_per_token: 2e-6`
- **THEN** la entrada se conserva con entrada 0 y salida 2,0 USD por millón

### Requirement: Índice sin prefijo de proveedor
Cada clave `proveedor/modelo` SHALL indexarse también por el texto tras la última `/`, en minúsculas. Si varias compiten por ese nombre, MUST ganar en este orden: la que tenga entrada o salida > 0 frente a la que tiene ambas a 0; la de un fabricante (`anthropic`, `openai`, `gemini`, `google`, `xai`, `deepseek`, `mistral`, `moonshot`, `zai`, `qwen`) frente a un revendedor; la clave lexicográficamente menor.

#### Scenario: Fabricante frente a revendedor
- **WHEN** existen `anthropic/claude-x` y `bedrock/claude-x` con precios > 0
- **THEN** `claude-x` resuelve al precio de `anthropic/claude-x`

#### Scenario: Precio cero pierde
- **WHEN** existen `openai/m` con ambos precios a 0 y `azure/m` con entrada 1e-6
- **THEN** `m` resuelve al precio de `azure/m`

#### Scenario: Desempate lexicográfico
- **WHEN** existen `azure/m` y `bedrock/m`, ambos revendedores con precio > 0
- **THEN** `m` resuelve al precio de `azure/m`

### Requirement: Descarga del catálogo en vivo
La app de escritorio SHALL descargar el catálogo de `https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json` con un GET sin cabeceras ni datos del usuario y un timeout total de 8 s, fuera del hilo de interfaz y del de ingesta. Un estado distinto de 200, un cuerpo que no es JSON o un catálogo con menos de 100 modelos válidos MUST tratarse como fallo.

#### Scenario: Respuesta de error
- **WHEN** la descarga recibe HTTP 503
- **THEN** cuenta como fallo y el catálogo vigente no cambia

#### Scenario: Catálogo demasiado pequeño
- **WHEN** la descarga devuelve un JSON con 99 modelos válidos
- **THEN** cuenta como fallo; con 100 modelos válidos se acepta

#### Scenario: Cuerpo no JSON
- **WHEN** la descarga devuelve HTML
- **THEN** cuenta como fallo

### Requirement: Caché del catálogo en disco
Tras una descarga válida la app SHALL escribir de forma atómica `pricing-cache.json`, en la carpeta de datos de la app, con `{ "schemaVersion": 1, "fetchedAt": <epoch ms>, "data": <JSON de LiteLLM> }`. La caché es válida si `schemaVersion == 1` y `0 <= ahora − fetchedAt < 86 400 000` ms; una caché inválida o ilegible MUST ignorarse sin borrarse.

#### Scenario: Caché justo en el límite
- **GIVEN** una caché con `fetchedAt = ahora − 86 400 000` ms
- **WHEN** se comprueba la caché
- **THEN** es inválida y se intenta descargar

#### Scenario: Caché un milisegundo antes del límite
- **GIVEN** una caché con `fetchedAt = ahora − 86 399 999` ms
- **WHEN** se comprueba la caché
- **THEN** es válida y no hay petición de red

#### Scenario: Caché del futuro
- **GIVEN** una caché con `fetchedAt = ahora + 1` ms
- **WHEN** se comprueba la caché
- **THEN** es inválida, se ignora y el archivo sigue en disco

#### Scenario: Otra versión de esquema
- **GIVEN** una caché reciente con `schemaVersion: 2`
- **WHEN** se comprueba la caché
- **THEN** es inválida y se ignora

#### Scenario: Descarga fallida no toca la caché
- **WHEN** una descarga falla
- **THEN** `pricing-cache.json` no se crea ni se modifica

### Requirement: Catálogo embebido
La app SHALL incluir un snapshot de LiteLLM (solo entradas con `mode` `chat`, `responses` o `completion`) y un relleno con entradas manuales y de models.dev, ambos en esquema LiteLLM, más metadatos con fecha de generación, SHA-256 del JSON de LiteLLM y número de modelos. El tamaño conjunto de snapshot y relleno MUST NOT superar 2 MiB.

#### Scenario: Tamaño embebido
- **WHEN** se compila la app
- **THEN** snapshot y relleno juntos ocupan 2 MiB o menos

#### Scenario: Modelos de la tabla anterior
- **WHEN** un modelo de la antigua tabla embebida no tiene en LiteLLM fila de su fabricante
- **THEN** aparece en el relleno como entrada manual con los mismos precios

### Requirement: Generación del catálogo embebido
Un script versionado (`npm run bundle-pricing`) SHALL generar snapshot, relleno y metadatos; MUST NOT ejecutarse en CI ni en el build. Una entrada manual MUST ir al relleno salvo que LiteLLM traiga fila del fabricante con su nombre. models.dev MUST aportar solo modelos de fabricantes del índice que no estén en otra fuente, y MUST omitirse (avisando por consola) si su licencia no es MIT.

#### Scenario: Modelo en LiteLLM y en las manuales
- **WHEN** un modelo está en las entradas manuales y en LiteLLM con una fila del fabricante (`openai/gpt-5.4` o `gpt-5.4`)
- **THEN** el relleno no lo contiene y el snapshot trae el precio de LiteLLM

#### Scenario: Manual que LiteLLM solo trae de revendedores
- **WHEN** un modelo está en las entradas manuales y LiteLLM solo lo trae de revendedores (`vertex_ai/claude-3-5-haiku`)
- **THEN** el relleno lo contiene como entrada manual

#### Scenario: models.dev frente a un revendedor de LiteLLM
- **WHEN** models.dev trae un modelo de fabricante que LiteLLM solo trae de un revendedor
- **THEN** no se añade al relleno

#### Scenario: Modelo de revendedor en models.dev
- **WHEN** models.dev trae un modelo de un proveedor que no es fabricante del índice
- **THEN** no se añade al relleno

#### Scenario: Licencia distinta de MIT
- **WHEN** la licencia de models.dev no es MIT
- **THEN** el relleno no contiene entradas de models.dev y el script lo indica por consola

### Requirement: Orden de carga del catálogo en la app
Al arrancar, antes de sincronizar los precios y sin red, la app SHALL usar el mismo catálogo que el servidor MCP: la caché si existe y tiene `schemaVersion == 1`, sea cual sea su antigüedad, y si no, snapshot ∪ relleno. El catálogo elegido MUST completarse con las entradas de snapshot y relleno que le falten, sin sustituir ninguna.

#### Scenario: Arranque sin red
- **GIVEN** no hay `pricing-cache.json` y la descarga falla por timeout
- **WHEN** la app arranca
- **THEN** el catálogo es snapshot ∪ relleno, el estado del catálogo es `snapshot` y los costes se calculan con él

#### Scenario: Arranque con caché vigente
- **GIVEN** una caché de hace 1 hora con `schemaVersion: 1`
- **WHEN** la app arranca
- **THEN** sincroniza los precios con esa caché una sola vez, no descarga y el refresco de fondo no vuelve a sincronizar

#### Scenario: Arranque con caché caducada y sin red
- **GIVEN** una caché de hace 10 días con `schemaVersion: 1` y la descarga falla
- **WHEN** la app arranca
- **THEN** usa esa caché, con estado `cache` y la fecha de la caché, igual que el servidor MCP

#### Scenario: Relleno de huecos
- **WHEN** el catálogo descargado no trae un modelo que sí está en el relleno
- **THEN** ese modelo conserva el precio del relleno

#### Scenario: El catálogo descargado gana
- **WHEN** un modelo está en la descarga y en el snapshot con precios distintos
- **THEN** se usa el precio de la descarga

### Requirement: Refresco de fondo del catálogo
Tras arrancar, la app SHALL comprobar el catálogo en segundo plano y cada 24 h con la app abierta: MUST descargar solo si la caché no existe o está caducada; si la descarga es válida, usarla y guardar la caché; si falla, conservar el catálogo vigente.

#### Scenario: Caché caducada con red
- **GIVEN** la app arrancó con una caché de hace 2 días
- **WHEN** el refresco de fondo descarga un catálogo válido
- **THEN** el catálogo pasa a `live`, se guarda la caché y se sincronizan los precios

### Requirement: Catálogo en el servidor MCP
El servidor MCP MUST NOT descargar nunca el catálogo. SHALL usar la caché si existe y tiene `schemaVersion == 1`, sea cual sea su antigüedad, y si no, snapshot ∪ relleno.

#### Scenario: Caché antigua
- **GIVEN** una caché de hace 10 días con `schemaVersion: 1`
- **WHEN** arranca el servidor MCP
- **THEN** usa esa caché, completada con snapshot y relleno, sin acceder a la red

### Requirement: Estado del catálogo
La app SHALL informar del catálogo vigente como `live` (descargado en esta sesión), `cache` (leído de la caché) o `snapshot` (embebido), con su fecha de actualización: `fetchedAt` para `live` y `cache`, y la fecha de generación de los metadatos para `snapshot`.

#### Scenario: Catálogo desde caché
- **WHEN** la app carga una caché válida con `fetchedAt = 1 800 000 000 000`
- **THEN** el estado es `{ "catalog": "cache", "updatedAt": 1800000000000 }`

### Requirement: Refresco forzado del catálogo
El usuario SHALL poder forzar una descarga ignorando el TTL. Si es válida, la app MUST guardar la caché, sustituir el catálogo, sincronizar los precios y devolver el nuevo estado; si falla, MUST devolver un error con el motivo sin cambiar catálogo, caché ni precios.

#### Scenario: Refresco forzado fallido
- **GIVEN** un catálogo `live` cargado
- **WHEN** el refresco forzado recibe HTTP 503
- **THEN** devuelve error, el catálogo y los precios no cambian

#### Scenario: Refresco forzado con caché válida
- **GIVEN** una caché de hace 1 hora
- **WHEN** el usuario fuerza el refresco y la descarga es válida
- **THEN** se descarga igualmente y el estado pasa a `live` con la fecha nueva

### Requirement: Resolución del precio de un modelo
El precio de un modelo guardado SHALL ser el primer acierto de esta cascada sobre el catálogo vigente: (1) alias incorporado; (2) clave exacta; (3) índice sin prefijo; (4) nombre canónico y repetir 2–3; (5) sin prefijo de router y repetir 2–4; (6) prefijo más largo; (7) comparación sin mayúsculas; (8) sin sufijo de variante y repetir 2–7 una vez. Sin acierto, el modelo MUST quedar sin precio.

#### Scenario: Alias incorporado
- **WHEN** se busca `claude-haiku-4.5` y el catálogo tiene `claude-haiku-4-5`
- **THEN** resuelve al precio de `claude-haiku-4-5`

#### Scenario: Sufijo de fecha
- **WHEN** se busca `claude-sonnet-4-5-20250929` y el catálogo solo tiene `claude-sonnet-4-5`
- **THEN** resuelve al precio de `claude-sonnet-4-5`

#### Scenario: Prefijo más largo
- **WHEN** se busca `gpt-5.4-mini-preview` y el catálogo tiene `gpt-5.4` y `gpt-5.4-mini`
- **THEN** resuelve al precio de `gpt-5.4-mini`

#### Scenario: Prefijo sin separador
- **WHEN** se busca `gpt-5.40` y el catálogo solo tiene `gpt-5.4`
- **THEN** no resuelve por prefijo

#### Scenario: Sufijo de variante
- **WHEN** se busca `deepseek-v3:cloud` y el catálogo tiene `deepseek-v3`
- **THEN** resuelve al precio de `deepseek-v3`

#### Scenario: Modelo desconocido
- **WHEN** se busca `modelo-inventado`
- **THEN** no hay precio

#### Scenario: Nombre canónico
- **WHEN** se busca `claude-opus-4-1@20250805[1m]` y el catálogo tiene `claude-opus-4-1`
- **THEN** quitar `@…` y `[…]` lleva a `claude-opus-4-1` y resuelve a su precio

#### Scenario: Prefijo de router
- **WHEN** se busca `omniroute:gpt-5.4` y el catálogo tiene `gpt-5.4`
- **THEN** quitar el prefijo de router `omniroute:` resuelve al precio de `gpt-5.4`

#### Scenario: Prefijo más largo con precio cero
- **WHEN** se busca `m-large-v2`, el catálogo tiene `m-large` con ambos precios a 0 y `m` con precio > 0
- **THEN** resuelve al precio de `m`

#### Scenario: Sin distinguir mayúsculas
- **WHEN** se busca `kimi-k2` y el catálogo solo tiene `Kimi-K2` con precio > 0
- **THEN** resuelve al precio de `Kimi-K2`; si ese precio fuera 0 en entrada y salida, no resolvería por este paso

### Requirement: Prioridad de fuentes al resolver
Si la clave exacta y el índice (pasos 3–4), o el nombre y su canónico (paso 5), aciertan en filas distintas, MUST ganar la que tenga precio y, después: fabricante en LiteLLM (clave sin prefijo o con prefijo de fabricante) > manual del relleno > revendedor en LiteLLM > models.dev; ante empate, la exacta o el nombre sin canonizar. SHALL aplicarse a los catálogos embebido, descargado y en caché; el origen informado MUST ser el de la fila usada.

#### Scenario: Fabricante frente a manual
- **WHEN** el catálogo descargado trae `anthropic/claude-x` y el relleno una entrada manual `claude-x`
- **THEN** `claude-x` resuelve al precio de `anthropic/claude-x` con origen `litellm`

#### Scenario: Manual frente a revendedor
- **WHEN** LiteLLM solo trae `vertex_ai/claude-x` y `vertex_ai/claude-x@20241022`, y el relleno una entrada manual `claude-x`
- **THEN** `claude-x` y `claude-x@20241022` resuelven a la entrada manual con origen `manual`

#### Scenario: Revendedor frente a models.dev
- **WHEN** LiteLLM solo trae `vertex_ai/claude-x` con precio y el relleno una entrada de models.dev `claude-x`
- **THEN** `claude-x` resuelve al precio de `vertex_ai/claude-x`; si esa fila tuviera entrada y salida a 0, resolvería a la de models.dev

### Requirement: Valores derivados de caché
Si el catálogo no trae lectura de caché, SHALL valer 0,1 × entrada. Si no trae escritura de caché, la escritura a 5 min SHALL valer 1,25 × entrada para nombres canónicos que empiezan por `claude-` y 0 en otro caso (OpenAI y Gemini no cobran la escritura en caché). La escritura a 1 h SHALL valer siempre 1,6 × escritura a 5 min. Las mismas reglas MUST aplicarse a las tarifas de tramo.

#### Scenario: Claude sin precios de caché
- **WHEN** `claude-sonnet-4-5` trae entrada 3e-6, salida 1,5e-5 y lectura 3e-7 sin escritura
- **THEN** su escritura a 5 min es 3,75 y a 1 h 6,0 USD por millón

#### Scenario: Modelo no Claude
- **WHEN** `gpt-x` (o `gemini-2.5-pro`) trae solo entrada 2e-6 y salida 8e-6
- **THEN** su lectura es 0,2 y su escritura a 5 min y a 1 h es 0 USD por millón

#### Scenario: Modelo no Claude con escritura publicada
- **WHEN** `gpt-6` trae `cache_creation_input_token_cost: 2.5e-6`
- **THEN** su escritura a 5 min es 2,5 y a 1 h 4,0 USD por millón

#### Scenario: Escritura publicada
- **WHEN** un modelo trae `cache_creation_input_token_cost: 5e-6`
- **THEN** su escritura a 5 min es 5,0 y a 1 h 8,0 USD por millón

### Requirement: Tramos de contexto largo
Para nombres canónicos que empiezan por `claude-` o `gpt-`, las claves `*_above_<n>k_tokens` SHALL definir un tramo con umbral `n × 1000` (el menor si hay varios). Las tarifas de tramo ausentes MUST tomarse de la tarifa base. Otros modelos MUST NOT tener tramo.

#### Scenario: Fila de LiteLLM con tramo
- **GIVEN** `anthropic/claude-sonnet-4-5` con entrada 3e-6, salida 1,5e-5, lectura 3e-7, `input_cost_per_token_above_200k_tokens: 6e-6` y `output_cost_per_token_above_200k_tokens: 2.25e-5`
- **WHEN** se carga el catálogo
- **THEN** `claude-sonnet-4-5` tiene base 3,0 / 15,0 / 0,3 / 3,75 / 6,0, umbral 200 000 y tramo 6,0 / 22,5 / 0,6 / 7,5 / 12,0 USD por millón

#### Scenario: Varios umbrales
- **WHEN** una entrada `gpt-*` trae claves `_above_128k_tokens` y `_above_272k_tokens`
- **THEN** su umbral es 128 000

#### Scenario: Modelo sin tramo
- **WHEN** `gemini-x` trae `input_cost_per_token_above_200k_tokens`
- **THEN** no tiene tramo

### Requirement: Avisos de licencias de terceros
El repositorio SHALL incluir en la raíz `THIRD_PARTY_NOTICES.md` con el texto de la licencia MIT y el copyright de AgentSeal (codeburn, lógica adaptada), de BerriAI (LiteLLM, datos del snapshot) y, si el relleno incluye entradas de models.dev, de SST (models.dev).

#### Scenario: Relleno con models.dev
- **WHEN** el relleno embebido contiene entradas de models.dev
- **THEN** `THIRD_PARTY_NOTICES.md` incluye el aviso MIT de models.dev junto a los de codeburn y LiteLLM
