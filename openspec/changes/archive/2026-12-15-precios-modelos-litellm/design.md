# Design

## Context

Estado actual (rama `feat/precios-modelos`, base `main` @ `b2a57de`):

- `src-tauri/src/pricing.rs`: `DEFAULT_PRICES` (L25–93, `(modelo, entrada, salida, lectura, escritura 5 min, escritura 1 h)` en USD/millón), `DATED_PRICES` (L95–107, solo `gemini-3.8-flash` desde `1_798_761_600_000`), `insert_defaults`/`seed_if_empty` (L109–135, llamado desde `db::prepare`, `db.rs:340`), `CallCost`/`PriceBook` (L137–203, usado por `ingest::WriteContext::load`, `ingest.rs:917`, y un test de `derived.rs:486`), `effective_prices`/`stored_prices`/`apply_overrides` (L205–275; llamado desde `lib.rs:47`, `ingest_thread.rs:220,247`, `mcp/src/main.rs:58`, test de `derived.rs:705`), `PriceRow`/`list_prices` (L277–378; `commands.rs:297`, `mcp/src/main.rs:162`), `normalize_model` (L380–405; proveedores).
- `derived::REFRESH_COSTS` (`derived.rs` L15–28) repite en SQL la fórmula de `PriceBook::cost` con el mismo orden de operaciones, uniendo `prices` por `valid_from <= ts`.
- `prices` (migración 0001): `(model, valid_from, input, output, cache_read, cache_write, cache_write_1h)`, PK `(model, valid_from)`. Los disparadores de 0005 marcan `has_price = NULL` en las llamadas del modelo al insertar/actualizar/borrar una fila; `derived::refresh` recalcula solo esas.
- Todas las escrituras pasan por el hilo escritor (`ingest_thread.rs`, `Job::AplicarPrecios(overrides, Reply)`).
- `db::data_dir()` (`db.rs:41`) es la carpeta de `cache.sqlite`. El MCP usa una base en memoria (`db::open_in_memory`) y escanea una vez al arrancar.
- `reqwest 0.13.5` y `rustls 0.23` ya están en `Cargo.lock` vía `tauri-plugin-updater`; `Cargo.toml` no declara cliente HTTP.
- Goldens de `src-tauri/tests/golden/` (`consultas_fixtures.txt`, `consultas_2m.txt`, `detalle_mcp_fixtures.txt`, `ingesta_*.txt`) dependen de los precios actuales.
- Frontend: `PriceSource = "default" | "edited" | "reported" | "missing"` (`src/lib/api.ts:276`), `SOURCES` y `showAll` en `src/views/Pricing.tsx`, mock en `src/dev/mock.ts:277`, diccionarios `en`/`pt`/`fr` en `src/lib/i18n.ts` (las claves son los textos en español).
- Referencia: codeburn `https://github.com/getagentseal/codeburn` @ `8afda100f43806eb221c162a5c3964bb03073f5d` (MIT, © 2026 AgentSeal), `src/models.ts`: L97 URL, L98 TTL, L118 multiplicador 1,6, L149–165 derivados de caché, L211–231 tramos, L315–320 saneamiento, L501–549 indexado, L662+ `BUILTIN_ALIASES`, L1226–1242 canónico, L1311–1328 `ROUTER_PREFIXES`, L1404–1486 cascada; `scripts/bundle-litellm.mjs` L5–22 fuentes.

Motivación: ver proposal.md (Why). Comportamiento: ver `specs/`.

## Goals / Non-Goals

**Goals:**
- Núcleo de catálogo puro (sin E/S) y testeable: parseo, saneamiento, indexado, derivados, tramos y resolución.
- Red y reloj detrás de traits inyectables; ningún test toca red ni reloj real.
- Una sola fórmula de coste, idéntica bit a bit en Rust (`PriceBook`) y SQL (`REFRESH_COSTS`).
- Sincronización de `prices` idempotente: sin escrituras cuando no cambia nada.

**Non-Goals:**
- Precio por fecha, modos de velocidad, búsquedas web, descuentos, OpenRouter, alias de usuario, overrides internos tipo `BUILTIN_PRICE_OVERRIDES`.
- Cambiar `normalize_model` o el valor guardado en `calls.model`.
- Mostrar las tarifas de tramo en la vista (solo se aplican al coste).
- Mutation testing del frontend y del script Node (no hay herramienta instalada; ver Riesgos).

## Decisions

### D1. Módulo `pricing/` en capas (puertos y adaptadores)
`src-tauri/src/pricing.rs` pasa a `src-tauri/src/pricing/`:
- `mod.rs`: `PriceBook`, `CallCost`, `Rates`, `sync_prices`, `list_prices`, `PriceRow`, `normalize_model` (sin cambios).
- `catalog.rs` (dominio puro): `parse_litellm(&str, Origin) -> Result<Catalog>`, saneamiento, indexado, derivados, tramos, `Catalog::merge_missing(&Catalog)`, `Catalog::resolve(&str) -> Option<(&Entry)>`.
- `aliases.rs`: `BUILTIN_ALIASES` y `ROUTER_PREFIXES` copiados de codeburn (L662+ y L1311–1328), con cabecera de atribución MIT.
- `source.rs` (aplicación): traits `Fetcher { fn fetch(&self) -> Result<String> }` y `Clock { fn now_ms(&self) -> i64 }`, lectura/validación/escritura atómica de la caché, `embedded_state()` (antes `load_startup()`), `refresh(fetcher, clock, dir, force) -> Result<CatalogState>`, `startup_catalog(data_dir)` (antes `load_for_mcp(dir)`, ver D16).
- `http.rs` (adaptador): `HttpFetcher` con `reqwest::blocking` (timeout total 8 s, GET sin cabeceras extra) y `SystemClock`.
Alternativa descartada: mantener un único `pricing.rs` (ya ~1000 líneas con tests; mezclaría E/S y dominio).

### D2. Representación interna
- `Entry { rates: Rates, tier: Option<(u64, Rates)>, origin: Origin }`, `Rates = [f64; 5]` en USD/millón (entrada, salida, lectura, escritura 5 min, escritura 1 h), ya con derivados aplicados.
- `Origin = Litellm | Snapshot | Manual | ModelsDev`; `CatalogState { catalog: Arc<Catalog>, kind: Live | Cache | Snapshot, updated_at: i64 }`.
- Con solo entrada u solo salida válida, la ausente vale 0 (decisión propia; la entrada se conserva según el saneamiento).
- Conversión: `precio_por_token × 1e6` (una sola multiplicación, para que el valor sea reproducible).
- Derivados y tramos se calculan al parsear, usando el nombre canónico de la clave sin prefijo para decidir `claude-`/`gpt-`. Umbral: menor `n` entre las claves `*_above_<n>k_tokens`; tarifas de tramo ausentes = base del mismo campo antes de derivar; luego se aplican los derivados sobre la entrada del tramo.

### D3. Índice sin prefijo
Solo las claves con `/` generan entrada en el índice (minúsculas, texto tras la última `/`); las claves sin `/` se encuentran por búsqueda exacta (paso 3) o sin mayúsculas (paso 8). Desempate (a) precio > 0, (b) fabricante, (c) clave menor, implementado como comparación de tuplas determinista (generalizado en D15 con la prioridad de fuentes).

### D4. Origen del relleno
`pricing-fallback.json` lleva en cada entrada el campo extra `"agentboard_source": "manual" | "modelsdev"`. `parse_litellm` recibe el origen por defecto del fichero y, solo para el relleno, lee ese campo; cualquier otro campo sigue ignorándose. Alternativas descartadas: dos ficheros de relleno (el requisito fija uno) o listar las claves manuales en el `.meta.json` (separa el dato de su origen).

### D5. Estado global del catálogo
`pricing::catalog::current() -> Arc<CatalogState>` y `set_current(CatalogState)` sobre un `static RwLock<Option<Arc<CatalogState>>>`; si está vacío, devuelve el embebido (snapshot ∪ relleno, parseado una vez con `OnceLock`). Así `WriteContext::load`, `ingest::scan_all` y los tests de integración no cambian de firma. Las funciones del dominio reciben `&Catalog` explícito; el global solo se lee en los bordes (escritor, comandos, MCP).
Alternativa descartada: pasar el catálogo por todas las firmas (`scan_all`, `WriteContext`, benches, ~10 tests de integración) sin beneficio funcional.
Los tests de integración y goldens instalan con `set_current` un catálogo fijo `src-tauri/tests/data/catalogo-pruebas.json` (esquema LiteLLM, generado una vez a partir de `DEFAULT_PRICES` actual), para que regenerar el snapshot no obligue a regrabar goldens.

### D6. Materialización y sincronización de `prices`
- Migración `0012_tramos_de_precio.sql`: `ALTER TABLE prices ADD COLUMN tier_threshold INTEGER` y `tier_input`, `tier_output`, `tier_cache_read`, `tier_cache_write`, `tier_cache_write_1h` `REAL`, todas nulables. Si `tier_threshold` no es NULL, todas las tarifas de tramo están rellenas (se materializan completas al sincronizar; sin `COALESCE` en la fórmula).
- `sync_prices(conn, &Catalog) -> Result<bool>` sustituye a `apply_overrides` (devuelve si escribió algo; los overrides desaparecen con D16). Filas deseadas: una por `SELECT DISTINCT model FROM calls` con precio resuelto, todas con `valid_from = 0`. Compara con lo guardado (precios + tramo); borra sobrantes (incluidas filas con `valid_from <> 0`), actualiza distintas, inserta nuevas y no toca las iguales; después `derived::refresh` en la misma transacción.
- Se ejecuta al arrancar (sustituye a `apply_overrides` en `lib.rs`, `rebuild` y MCP) y al cambiar el catálogo.
- `db::prepare` deja de sembrar precios.

### D7. Fórmula única con tramo
Selección de tarifas: `prompt = input + cache_read + cache_write`; si hay umbral y `prompt > umbral`, tarifas de tramo; si no, base. Después la fórmula actual sin cambios de orden.
- Rust: `PriceBook` guarda `HashMap<String, (Rates, Option<(i64, Rates)>)>`, elige el array y aplica la misma expresión que hoy.
- SQL: en `REFRESH_COSTS` cada tarifa pasa a `CASE WHEN p.tier_threshold IS NOT NULL AND calls.input_tokens + calls.cache_read + calls.cache_write > p.tier_threshold THEN p.tier_x ELSE p.x END`, y el `JOIN` pasa a `p.model = calls.model` (sin subconsulta de `valid_from`).
- Test de equivalencia: mismo conjunto de llamadas (bajo, en y sobre el umbral, con y sin 1 h, sin precio con y sin coste reportado) calculado por `PriceBook` y por `REFRESH_COSTS`, comparando con `f64::to_bits`.

### D8. Modelos nuevos en la ingesta
`WriteContext` guarda el `Arc<Catalog>` vigente al cargar el lote. Al escribir una llamada cuyo modelo no está en el `PriceBook`, resuelve con el catálogo ; si hay precio, inserta la fila en `prices` (misma transacción) y en el `PriceBook`, y calcula el coste. Un modelo que no resuelve se recuerda en un `HashSet` del lote para no repetir la cascada.
Nota: el disparador `prices_cost_insert` marcará pendientes las llamadas previas de ese modelo (no las hay salvo carreras); `derived::refresh` al final del lote las recalcula con el mismo resultado.

### D9. Hilos y trabajos del escritor
- Nuevo `Job::SincronizarPrecios(Option<Reply>)`: el escritor ejecuta `sync_prices` con `current()`; si escribió o el catálogo es otro (D16), invalida como hoy (`Touched::everything()`).
- Hilo `pricing-refresh` arrancado en `lib.rs` tras abrir la base, que ya arrancó con `startup_catalog` (D16); después `refresh(force = false)`, que solo descarga si la caché falta o está caducada; si el catálogo cambió, `set_current` + envía `SincronizarPrecios(None)`; duerme 24 h y repite. Nunca bloquea UI ni ingesta.
- `refresh_prices` (comando Tauri async): `spawn_blocking` → `refresh(force = true)`; si ok, `set_current`, envía `SincronizarPrecios(Some(reply))`, espera la respuesta y devuelve `PricingStatus`; si falla, `Err(motivo)` sin cambios.
- Un `Mutex` en `source.rs` serializa refrescos (automático y forzado) para no escribir la caché a la vez.

### D10. Cliente HTTP
`reqwest = { version = "0.13", default-features = false, features = ["blocking", <tls rustls que ya activa el updater>] }` en `src-tauri/Cargo.toml`. Antes de fijar las features, `cargo tree -e features -i reqwest` para reutilizar exactamente el backend TLS/cripto ya compilado. Verificación: `cargo tree -d` no debe mostrar dos versiones de `reqwest` ni de `rustls`. `blocking` se elige sobre async porque la descarga va siempre en un hilo propio o `spawn_blocking`.

### D11. Contratos expuestos
- `PriceRow.source`: `litellm | snapshot | manual | modelsdev | reported | missing`. `list_prices(conn, filter, &Catalog)`: el origen de cada fila con precio se obtiene resolviendo el modelo en el catálogo (no se guarda en `prices` para que un cambio de origen sin cambio de precio no provoque escrituras ni recálculos). Si un modelo tiene fila en `prices` pero ya no resuelve (catálogo cambiado y aún sin sincronizar), se informa con el origen del catálogo embebido o `missing`.
- `pricing_status` → `{ "catalog": "live" | "cache" | "snapshot", "updatedAt": <epoch ms> }`; `generatedAt` ISO del meta se convierte a epoch ms al cargar.
- MCP `get_prices` → `{ "catalog", "updatedAt", "prices" }`; actualizar su descripción en `mcp/src/main.rs` (lista de orígenes nueva).
- Frontend: `PricingStatus` y `refreshPrices()` en `api.ts`; `SOURCES` nuevos (`litellm` «LiteLLM», `snapshot` «Snapshot», `manual` «Manual», `modelsdev` «models.dev»); se elimina el toggle `showAll` y su enlace (ya no hay modelos sin usar que mostrar); cabecera con «Catálogo: {origen} · actualizado {fecha}» y botón «Actualizar precios» con estado ocupado y error.

### D12. Script de bundle
`scripts/bundle-pricing.mjs` con funciones puras exportadas (`filterLitellm`, `toLitellmEntry`, `mergeSources`, `isMitLicense`, `buildMeta`) y un `main` que hace la E/S (fetch de LiteLLM, models.dev y `https://raw.githubusercontent.com/sst/models.dev/dev/LICENSE`; si la rama no existe, `main`). Entradas manuales en `scripts/pricing-manual.json` (esquema LiteLLM, convertidas una vez desde `DEFAULT_PRICES`: lectura → `cache_read_input_token_cost`, escritura 5 min → `cache_creation_input_token_cost`). Escribe `src-tauri/data/litellm-snapshot.json`, `pricing-fallback.json` y `pricing-snapshot.meta.json` con JSON compacto (sin indentación) para respetar los 2 MiB; falla si se superan. Tests con vitest en `scripts/__tests__/bundle-pricing.test.mjs`.

### D13. Alias y prefijos de router
Se copian literalmente (con comentario de procedencia y licencia) en `aliases.rs`. `ROUTER_PREFIXES` de codeburn: `omniroute:`, `cp/`, `cline-pass/`, `cline-free/`, `cmd/`, `antigravity/`, `orcarouter/`, `cliproxy/` (sin distinguir mayúsculas). Como `calls.model` ya está normalizado (minúsculas, sin `/`), en la práctica solo `omniroute:` puede aparecer; se copia la lista entera por fidelidad y coste nulo.

### D14. Decisiones tomadas durante la implementación
- Tramo: entrada y salida ausentes en el tramo toman la base; lectura y escritura de caché ausentes en el tramo se derivan de la entrada del tramo (no de la base publicada), como exige el escenario «Fila de LiteLLM con tramo» (lectura de tramo 0,6 con lectura base publicada 0,3). Solo cuentan las claves de tramo con valor válido; el umbral satura en `u64::MAX`.
- Índice sin prefijo: el «proveedor» de una clave es su primer segmento (`openrouter/openai/x` es de revendedor).
- Prefijo más largo (paso 6 tras D16; 7 en la numeración original): candidatos = claves sin `/` y nombres del índice, de más largo a más corto; separadores `-`, `:`, `@`; si el resto empieza por otra versión (1–2 dígitos seguidos de fin, `-` o `.`) el paso termina sin acierto (como codeburn); las entradas con entrada y salida a 0 se saltan.
- Migración de los precios ya guardados: subir el esquema a 12 hace que `db::validate` descarte la caché anterior y se reconstruya desde los logs (mecanismo existente), así que las filas sembradas y las de `valid_from <> 0` no sobreviven; `sync_prices` además las borra si apareciesen. Los precios del usuario se eliminan después (D16).
- `DATED_PRICES` se quitó junto con la fórmula por fecha (3.4), antes que `DEFAULT_PRICES` (3.9), porque la unión solo por modelo es incompatible con varias filas por modelo.
- `REFRESH_COSTS` se compone en tiempo de compilación (`concat!` + macro `rate!`) con `LEFT JOIN prices p ON p.model = calls.model`, sin subconsulta correlacionada, para conservar la búsqueda por índice.
- Ingesta (D8): `WriteContext` guarda `PriceBook` y los modelos sin precio en `RefCell` (el contexto se comparte por referencia en el lote). Si un `SAVEPOINT` de archivo se deshace tras materializar un precio, el libro del lote lo conserva y la fila falta hasta la siguiente sincronización (mismo coste al recalcular); se acepta por ser un camino de error.
- Tests unitarios que insertan llamadas por SQL usaban el fixture `pricing::tests::open_with_old_prices()` (la antigua tabla materializada; D16 los migra a `sync_prices` sobre el catálogo de pruebas); los de integración y benches llaman a `common::install_test_catalog()` desde `providers()`, `versioned_fixture_providers()` y los `scan` de `equivalencia_ingesta`.
- `rustls::crypto::ring::default_provider` está obsoleto en rustls 0.23.48; se usa igual que el updater (único backend compilado) con `#[allow(deprecated)]` justificado.
- Ingesta y MCP: `list_prices` lista los usados en el filtro; un modelo con fila en `prices` que ya no resuelve toma el origen del embebido o `missing`. `refresh_prices`/`pricing-refresh` usan `apply_forced_refresh`/`background_cycle` con instalación y sincronización inyectadas (tests sin tocar el global). Sin carpeta de datos no hay refresco (catálogo embebido); `write_cache` crea la carpeta si falta.
- Vista: etiquetas de catálogo «en vivo», «en caché», «integrado»; «LiteLLM» y «models.dev» no se traducen (nombres propios). Se quitan del diccionario «Por defecto» y el enlace de modelos sin usar.
- OpenRouter: fuera de alcance (Non-Goal); el script solo usa LiteLLM, entradas manuales y models.dev.
- Paso 6 (5 tras D16) repite 3–5 (2–4) sin alias (literal del requisito). Paso 8 (7 tras D16) compara el nombre en minúsculas con las claves con precio en minúsculas (empate: clave menor).

### D15. Prioridad de fuentes y escritura de caché fuera de Claude (revisión tras comparar con la tabla anterior)
Al comparar `scripts/pricing-manual.json` con el snapshot salieron dos sobrecobros: (a) si LiteLLM no trae fila del fabricante, ganaba la de un revendedor sobre la entrada manual oficial (`claude-3-5-haiku` de `vertex_ai/…` a 1/5 en vez de 0,8/4; `gemini-3-pro-preview` de `vertex_ai/…`), porque el script dejaba fuera del relleno cualquier manual cuyo nombre sin prefijo estuviera en LiteLLM; (b) la escritura de caché derivada = entrada en modelos no Claude, cuando OpenAI y Gemini no la cobran (la tabla anterior la tenía a 0).
- Prioridad única `Precedence = Maker < Manual < Reseller < ModelsDev`, calculada por fila a partir de su `Origin` y de su clave (`Litellm`/`Snapshot` sin `/` o con primer segmento en `MAKERS` = fabricante). El rango de una fila es `(sin precio, precedencia)`; el índice sin prefijo desempata además por clave menor (sustituye al desempate de D3 con el mismo resultado entre filas de LiteLLM).
- Resolución: los pasos 3–4 comparan la clave exacta con la del índice y los pasos 5 comparan el nombre con su canónico, quedándose con el mejor rango (empate: la exacta / el nombre). Así una manual `claude-x` gana a `vertex_ai/claude-x@…` y una fila `anthropic/claude-x` del catálogo descargado gana a la manual aunque esta tenga la clave exacta. El origen informado sale de la fila elegida. El resto de pasos no cambia.
- Script: una manual va al relleno salvo que LiteLLM traiga fila del fabricante con su nombre (`LITELLM_MAKERS`, copia de `MAKERS`); models.dev sigue excluido si el nombre está en cualquier fuente. El relleno se regeneró con el mismo snapshot (sin red) y añade como manuales `claude-opus-4`, `claude-sonnet-4`, `claude-3-5-haiku`, `gemini-3-pro`, `gemini-3-pro-preview` y `gemini-3-flash` (este último no se usa: el alias `gemini-3-flash` → `gemini-3-flash-preview` lleva a la fila del fabricante, 0,5/3).
- Escritura derivada: sin `cache_creation_input_token_cost`, Claude = 1,25 × entrada y el resto 0 (también 1 h y tramos). Un precio publicado, incluido 0, se respeta.
Alternativas descartadas: indexar también las claves sin `/` (cambia el paso 8 y deja que filas a 0 resuelvan sin distinguir mayúsculas); usar la manual siempre que exista (contradice «el catálogo descargado gana» cuando el fabricante publica precio).

### D16. Precios de solo lectura y arreglos de la auditoría
Los precios salen del catálogo oficial y se elimina su edición por el usuario. Una auditoría posterior encontró además incoherencias que se corrigen aquí.
- Sin precios del usuario: se quitan `PriceOverride`/`price_overrides` de `settings.rs`, el origen `edited`, `Job::AplicarPrecios`/`apply_prices`, el cierre de precios de `IngestThread::spawn` y `price_overrides()` del MCP. `sync_prices(conn, &Catalog)` y `list_prices(conn, filter, &Catalog)`. La cascada pierde el paso del precio del usuario (8 pasos) y nada elimina ya el tramo de un modelo.
- Compatibilidad: `Settings` no usa `deny_unknown_fields`; un `settings.json` con `priceOverrides` se carga sin error, el campo se ignora y al guardar ya no se escribe (golden `tests/data/settings-con-precios-editados.json`). Los precios que el usuario hubiera editado dejan de aplicarse: sus modelos pasan al precio del catálogo o, si no resuelven, al coste del agente o a «falta precio». No se migran a ningún sitio.
- Vista Precios de solo lectura: precios como texto, origen, llamadas y coste; se quitan edición, «+ Añadir modelo», «Importar JSON», «Guardar precios», «Restablecer» y «Restaurar valores por defecto», sus textos en todos los idiomas y las clases CSS sin uso (`src-default` pasa a `src-catalog`). El aviso de modelos sin precio deja de invitar a escribirlos y el enlace de la portada pasa de «Añadir ›» a «Ver más ›».
- Arranque: `source::startup_catalog(data_dir)` (caché de cualquier antigüedad con `schemaVersion` 1, si no embebido) lo usan la app, antes del primer `sync_prices`, y el MCP. Con caché vigente el ciclo de fondo no descarga ni cambia nada (un solo recálculo como mucho); con caché caducada y sin red la app se queda con la caché, igual que el MCP. `load_startup` pasa a `embedded_state`.
- Vista al cambiar el catálogo: el escritor recuerda el estado (`kind`, `updatedAt`) del catálogo de la última sincronización (`CatalogSync`) y avisa con `Touched::everything()` si cambia, aunque no escriba ninguna fila; «Actualizar precios» invalida además todas las consultas (`refreshCatalog`). Así el origen calculado al vuelo por `list_prices` no se queda viejo.
- Aviso «modelo caro»: `input_price` lee `prices` con `valid_from = 0` y, sin fila (modelo no usado), resuelve en el catálogo vigente; `expensive_model` recibe el catálogo.
- Guard `valid_from = 0`: `REFRESH_COSTS` une `prices` con `AND p.valid_from = 0` (sigue usando el índice) y `PriceBook::load`/`list_prices` filtran igual, para que una fila residual no cambie el coste ni dé dos precios a un modelo.
- Tests: los unitarios que insertan llamadas por SQL pasan a `db::open_in_memory()` + `sync_prices` sobre el catálogo de pruebas (solo modelos usados); `tests/fixtures.rs` instala el catálogo de pruebas.
- Specs: «Precios del usuario» pasa a REMOVED. «Grupos de marca plegables» y «Coste precalculado por llamada» pierden escenarios que ya no aplican (cambios sin guardar, JSON importado, precio editado, precio por defecto de una versión); como un MODIFIED no puede quitar escenarios, se retiran (REMOVED) y se añaden como «Grupos de marca plegables de solo lectura» y «Coste precalculado con el precio del catálogo». El arranque y el refresco de fondo del catálogo se separan en dos requisitos, y la vista de solo lectura y su refresco al cambiar el catálogo en otros dos.
- Documentación: README, CONTRIBUTING y wiki describen el módulo `pricing/`, el catálogo, `pricing-cache.json`, el GET anónimo cada 24 h y la vista de solo lectura; `get_prices` del cambio `servidor-mcp` usa el formato nuevo.
Alternativas descartadas: conservar los precios del usuario como capa encima del catálogo (dos fuentes de verdad; el usuario ha decidido quitarla); migrar los precios editados a entradas manuales del relleno (el relleno es de la app, no del usuario); emitir `data:changed` en cada sincronización (invalidaría la caché de resultados sin motivo).

### D17. Modelos locales gratuitos
Los modelos que corren en la máquina del usuario (Ollama, LM Studio, GGUF) no tienen precio en el catálogo y aparecían como «falta precio» o con el coste que reporta el agente. Se tratan como gratuitos con el criterio de codeburn (MIT, © 2026 AgentSeal, `looksLikeLocalModel`/`recordedCostFallback`).
- Detección: función pura `pricing::local::looks_like_local_model(name)` sobre el nombre guardado en `calls.model` (ya pasado por `normalize_model`, que conserva la etiqueta `:tag` y los sufijos de cuantización), sin distinguir mayúsculas. No es local una versión de Bedrock al final (`-<n>:<n>` o `-v<n>:<n>`, p. ej. `…-v1:0`, `openai.gpt-oss-120b-1:0`) ni un ARN `arn:aws:bedrock:`. Es local un nombre con `:` que no empieza por `http` (etiqueta `llama3.1:8b`) o que termina en `-`/`_` seguido de `bf16`, `fp16`, `gguf`, `f16`, `f32` o `q2`…`q8` con variantes opcionales `_x` (`q4_k_m`). Única diferencia con codeburn: admite varios segmentos `_x` tras el nivel (su regex solo admite uno y no reconocería `q4_k_m`, la cuantización más común de GGUF). Sin crate `regex` (no es dependencia directa): comparaciones de texto de la biblioteca estándar.
- Orden: el catálogo va primero. `resolve_price(model, catalog)` devuelve el precio del catálogo si es facturable (entrada o salida > 0); si no y el nombre parece local, el precio local (las cinco tarifas a 0, sin tramo, origen `local`); si no, el del catálogo a cero, o nada. Lo usan `wanted_prices` (`sync_prices`), `materialize_price` (ingesta) y el origen de `list_prices`.
- Coste: el local se materializa en `prices` con tarifas a 0, así que `has_price = 1`, `cost_usd = 0` y `cache_savings_usd = 0`, ignorando `cost_reported`, igual en `PriceBook::cost` y `REFRESH_COSTS` (bit a bit) sin tocar la fórmula ni el SQL.
- Origen `local` en `PriceRow.source` (vista Precios «Local (gratis)» en todos los idiomas, clase `src-local`, `api.ts`, `mock.ts`; `get_prices` del MCP). No es «falta precio»: no va arriba de la vista ni cuenta en `unpriced_models` ni en el aviso de modelos sin precio, en la app y en el MCP.
Alternativas descartadas: usar el coste reportado de un local (un modelo local no cuesta dinero por definición); comprobar la etiqueta antes que el catálogo (un `:thinking` o `:cloud` con precio en el catálogo dejaría de cobrarse); añadir el crate `regex` (una dependencia directa para una expresión).

### D18. Modelos gratuitos de un proveedor (OpenCode Zen, OpenRouter)
OpenCode Zen ofrece modelos gratuitos (`providerID: "opencode"`, p. ej. `big-pickle` o `*-free`) que no están en LiteLLM; salían como «Coste del agente» o «falta precio». Se tratan como gratuitos con una fuente propia `free` en lugar de reutilizar `local`: no corren en la máquina del usuario y la etiqueta «Local» sería falsa.
- Detección genérica, sin nombres pensados para una máquina: (1) por el nombre, `pricing::free::looks_like_free_model` (sufijo `-free` de Zen o `:free` de OpenRouter, y `big-pickle` como único caso conocido sin sufijo); (2) por el dato, `pricing::free::reported_free_models`: un modelo con al menos una llamada con tokens (`input + output + cache_read + cache_write > 0`) y coste reportado exactamente 0 en todas ellas (un `NULL` lo descarta: ese agente no reporta coste).
- Proveedor: `opencode.rs` guarda el modelo como `providerID/modelID` pasado por `normalize_model`, que quita el prefijo, así que `calls.model` no conserva el proveedor. En vez de una columna nueva (migración y reingesta), la regla usa el coste reportado, que solo existe en agentes que lo reportan, y el catálogo va siempre primero: un modelo de pago usado vía OpenCode (`anthropic/claude-*`) conserva su precio aunque el proveedor reporte 0 (p. ej. suscripción de Copilot).
- Orden en `resolve_price(model, catalog, reported_free)`: catálogo facturable → gratuito por nombre → local → gratuito por coste reportado → catálogo a cero. El nombre va antes que local para que `x:free` no salga como local; el coste reportado, después, para que un Ollama que reporta 0 siga siendo local.
- Precio: se materializa con las cinco tarifas a 0 (como `local`), así que `has_price = 1` y `cost_usd = 0` aunque el proveedor reporte coste. `sync_prices` calcula el conjunto por coste reportado en cada sincronización: si una llamada posterior reporta coste, el precio a 0 se borra y vuelve a valer el coste reportado. En la ingesta (`materialize_price`) solo se aplica el nombre; el gratuito por coste reportado se lista como `free` desde `list_prices` aunque aún no tenga fila en `prices`.
- Origen `free` en `PriceRow.source`, vista Precios «Gratis» (es/en/pt/fr), chip «Gratis» en Por modelo, clase `src-free`, `api.ts`, `mock.ts` y `get_prices` del MCP.
Alternativas descartadas: reutilizar `local` (etiqueta engañosa); añadir `provider` a `calls` (migración y reingesta completa para un caso que el coste reportado ya distingue); fiarse solo del nombre (los gratuitos de Zen cambian con el tiempo).

## Risks / Trade-offs

- [Las llamadas históricas pasan a valorarse con el precio actual] → Consecuencia aceptada; se documenta en el commit de eliminación de `DATED_PRICES` y en el resumen final.
- [El catálogo de LiteLLM cambia de formato o trae datos erróneos] → Saneamiento, mínimo de 100 modelos, relleno de huecos con embebido y entradas manuales en el relleno (los precios propios del usuario se retiraron en D16).
- [Recalcular costes al cambiar el catálogo en un historial grande] → Solo se tocan filas de `prices` que cambian; los disparadores limitan el recálculo a esos modelos.
- [Global mutable del catálogo] → Escritura solo desde el hilo de refresco y el comando forzado (serializados); lectura vía `Arc` inmutable.
- [`f64` distinto entre Rust y SQL] → Mismo orden de operaciones, tarifas materializadas sin `COALESCE`, test con `to_bits`.
- [Privacidad] → GET anónimo, sin cabeceras ni datos del usuario; nada se envía.
- [Snapshot desactualizado entre versiones] → Solo afecta a usuarios sin red; el script se ejecuta antes de cada release (manual).
- [Sin mutation testing en TS/JS] → No hay Stryker instalado y añadirlo excede el alcance; se compensa con tests de funciones puras con particiones y límites. `cargo-mutants --in-diff` cubre el Rust cambiado; `HttpFetcher`/`SystemClock` (adaptadores finos) quedan excluidos con justificación.
- [El cambio `servidor-mcp` en curso describía `get_prices` como array con origen `default`] → Su escenario ya usa el contrato de este cambio (D16).

## Migration Plan

1. La migración 0012 añade columnas nulables (compatible con bases existentes).
2. En el primer arranque, `sync_prices` borra las filas sembradas no usadas y las de `valid_from <> 0`, y reescribe las usadas con el precio del catálogo: los costes de esos modelos se recalculan una vez.
3. Rollback: volver a la versión anterior exige reconstruir la caché (la base es reconstruible desde los logs; las columnas nuevas no molestan a versiones anteriores, pero sus filas de `prices` no tendrían los precios sembrados).

## Open Questions

- Ninguna que afecte a specs o tareas.
