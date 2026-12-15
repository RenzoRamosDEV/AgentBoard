-- Las grafías de una misma ruta de Windows (`c:\x`, `C:/x/`) ya son un solo proyecto. Subir la
-- versión hace que una caché anterior se borre y se reconstruya leyendo los logs.
DELETE FROM projects WHERE id NOT IN (SELECT project_id FROM sessions WHERE project_id IS NOT NULL);
