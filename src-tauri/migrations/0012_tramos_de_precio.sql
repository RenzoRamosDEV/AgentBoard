-- Tramo de contexto largo del precio de un modelo: si los tokens de prompt de una llamada superan
-- tier_threshold, todas sus tarifas son las tier_*. Si tier_threshold no es NULL, todas las
-- tarifas de tramo están rellenas.
ALTER TABLE prices ADD COLUMN tier_threshold INTEGER;
ALTER TABLE prices ADD COLUMN tier_input REAL;
ALTER TABLE prices ADD COLUMN tier_output REAL;
ALTER TABLE prices ADD COLUMN tier_cache_read REAL;
ALTER TABLE prices ADD COLUMN tier_cache_write REAL;
ALTER TABLE prices ADD COLUMN tier_cache_write_1h REAL;
