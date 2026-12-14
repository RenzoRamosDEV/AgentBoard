-- Huella de lo leído de cada log (sus primeros y últimos bytes antes del offset): delata un archivo
-- sustituido aunque conserve la identidad o el sistema no la dé (Windows), antes de seguir leyendo
-- desde un cursor ajeno. Subir la versión hace que una caché anterior se borre y se reconstruya
-- leyendo los logs, así que todas las filas la tienen.
ALTER TABLE file_state ADD COLUMN fingerprint BLOB;
