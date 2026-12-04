# Design

## Context

La caché es incremental: corregir el parser no retira las llamadas ya guardadas.

## Decisions

- El filtro se aplica solo a `token_count`; los `token_usage_record` no cambian.
- `total_tokens` sin desglose no se puede valorar ni repartir, así que no cuenta.
- Se añade la migración 11 para subir la versión de esquema: una caché de otra versión se borra y se reconstruye.
- Textos neutros («Todo en local») en lugar de depender del ajuste «Solo memoria»: el panel lateral no necesita conocer los ajustes.

## Risks / Trade-offs

- La primera apertura tras actualizar vuelve a leer todos los logs.
- Una sesión formada solo por registros vacíos deja de tener llamadas.
