# Proposal

## Why

Los precios de los modelos están escritos a mano en `src-tauri/src/pricing.rs` (`DEFAULT_PRICES`, `DATED_PRICES`): cada vez que un proveedor cambia un precio o saca un modelo hay que revisar la tabla y publicar una versión nueva. Se adopta el enfoque de codeburn (MIT, © 2026 AgentSeal): catálogo de LiteLLM descargado en runtime con caché de 24 h y un snapshot embebido como respaldo, para que los precios se actualicen solos, sin publicar versión y sin reimportar sesiones.

## What Changes

- Nuevo catálogo de precios en formato LiteLLM con un único parser (`parse_litellm`), saneamiento de valores e indexado por nombre sin prefijo de proveedor.
- Fuentes del catálogo: descarga en vivo de LiteLLM (hilo de fondo, timeout 8 s, `reqwest` ya presente en `Cargo.lock`), caché en disco `pricing-cache.json` (TTL 24 h, escritura atómica), snapshot de LiteLLM embebido y fichero de relleno embebido (entradas manuales + models.dev).
- Nuevo script `scripts/bundle-pricing.mjs` (`npm run bundle-pricing`) que genera snapshot, relleno y metadatos; su salida se versiona.
- Resolución en cascada nombre guardado → precio (alias incorporados, clave exacta, sin prefijo, canónico, prefijos de router, prefijo más largo, sin mayúsculas, sufijos).
- Tramos de contexto largo (`*_above_<n>k_tokens`) para `claude-*` y `gpt-*`, y valores derivados de caché cuando el catálogo no los publica.
- Migración `0012_tramos_de_precio.sql` con columnas de tramo en `prices`; `prices` pasa a materializar solo los modelos usados, todos con `valid_from = 0`.
- **BREAKING**: se eliminan `DEFAULT_PRICES`, `DATED_PRICES`, `insert_defaults` y `seed_if_empty`. Las llamadas históricas se valoran con el precio actual del catálogo (se pierde la semántica de precio por fecha).
- **BREAKING**: `PriceRow.source` cambia `default` por `litellm` / `snapshot` / `manual` / `modelsdev` y desaparece `edited`; `list_prices` solo devuelve los modelos usados.
- **BREAKING**: se elimina la edición de precios por el usuario (`priceOverrides` en `settings.json`, edición, importación de JSON y «Restaurar valores por defecto» en la vista Precios), porque los precios salen del catálogo oficial. Un `settings.json` con `priceOverrides` se sigue leyendo; el campo se ignora y no se vuelve a escribir. La vista Precios queda de solo lectura.
- Nuevos comandos Tauri `pricing_status` y `refresh_prices`; la vista Precios muestra origen, fecha del catálogo y botón «Actualizar precios», y se refresca al cambiar el catálogo aunque no cambie ningún precio.
- La app arranca con el mismo catálogo que el servidor MCP (caché de cualquier antigüedad o embebido) y el aviso «modelo caro» resuelve el precio del modelo de referencia en el catálogo cuando no se ha usado.
- **BREAKING** (MCP): `get_prices` devuelve `{ catalog, updatedAt, prices }` en lugar de un array.
- Nuevo `THIRD_PARTY_NOTICES.md` (codeburn, LiteLLM y, si procede, models.dev).

## Capabilities

### New Capabilities
- `catalogo-precios`: origen, formato, saneamiento, caché, actualización y resolución del catálogo de precios de modelos.

### Modified Capabilities
- `precios-modelos`: fórmula de coste con tramos y sin precio por fecha, desaparición de la tabla inicial embebida y de los precios del usuario, origen de cada precio (con modelos locales gratuitos), listado limitado a modelos usados, vista de solo lectura con estado y refresco del catálogo, respuesta de `get_prices`.
- `rendimiento`: el coste precalculado deja de depender de la fecha de la llamada y se recalcula cuando cambia el catálogo.
- `insights`: el aviso de modelo caro obtiene el precio del modelo de referencia del catálogo si no está materializado.

## Impact

- Backend: `src-tauri/src/pricing.rs` (pasa a módulo `pricing/`), `settings.rs`, `findings.rs`, `db.rs`, `derived.rs`, `ingest.rs`, `ingest_thread.rs`, `commands.rs`, `lib.rs`, `src-tauri/mcp/src/main.rs`, nueva migración `src-tauri/migrations/0012_tramos_de_precio.sql`, nuevos datos `src-tauri/data/*.json`.
- Dependencias: `reqwest` declarado en `src-tauri/Cargo.toml` con la misma versión (0.13) y TLS rustls que ya resuelve `tauri-plugin-updater`; sin cliente HTTP nuevo.
- Frontend: `src/views/Pricing.tsx`, `src/views/Overview.tsx`, `src/lib/api.ts`, `src/lib/i18n.ts`, `src/dev/mock.ts`, `src/styles.css`.
- Documentación: `README.md`, `CONTRIBUTING.md` y `docs/wiki/` (catálogo, caché, petición GET y vista de solo lectura).
- Herramientas: `scripts/bundle-pricing.mjs`, `package.json`.
- Tests: goldens de `src-tauri/tests/golden/` se regeneran con un catálogo fijo de pruebas.
- Red: una petición GET anónima a `raw.githubusercontent.com` como mucho cada 24 h mientras la app está abierta, más las forzadas por el usuario.
- Licencias: `THIRD_PARTY_NOTICES.md` en la raíz.
