-- Fusiones de proyectos: una carpeta fusionada en otro proyecto guarda aquí su raíz y su nombre
-- propios (los de la ingesta) mientras `repo_root` y `name` son los del principal; separarla los
-- devuelve tal cual. NULL = sin fusionar. Subir la versión hace que una caché anterior se borre y
-- se reconstruya leyendo los logs.
ALTER TABLE projects ADD COLUMN own_root TEXT;
ALTER TABLE projects ADD COLUMN own_name TEXT;
