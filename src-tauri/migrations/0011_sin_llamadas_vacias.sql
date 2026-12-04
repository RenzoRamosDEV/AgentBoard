-- Los `token_count` de Codex sin consumo ya no son llamadas. Subir la versión hace que una caché
-- anterior se borre y se reconstruya leyendo los logs.
DELETE FROM calls
WHERE model = '' AND input_tokens = 0 AND output_tokens = 0 AND cache_read = 0 AND cache_write = 0;
