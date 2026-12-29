# Proposal

## Why

Las fases de rendimiento 0–5 y `cpu-en-reposo` se midieron antes de la v3. Desde entonces llegaron la integración con GitHub (perfil, pull requests y su detalle), la fusión de proyectos y el frontend nuevo, sin auditar. Una revisión del código encontró trabajo repetido con cada aviso de datos (uno por segundo mientras un agente trabaja), pasos en serie que podrían ir en paralelo y cachés que crecen sin límite.

## What Changes

**Interfaz**
- Las consultas que no dependen de los logs (cuenta y perfil de GitHub, pull requests y su detalle, versión de la app) dejan de recargarse con cada aviso de datos. El resumen de Git se refresca como mucho con un intervalo mínimo. Guardar solo el tema o el acento no invalida los datos.
- La caché de consultas conserva la respuesta anterior si la nueva es igual, y así no vuelve a pintar.
- «Hoy en vivo» usa una clave estable y deja de expulsar de la caché los datos de otras pantallas.
- El calendario de contribuciones, el área apilada, el shell (barra superior y menú), la tabla virtual y el detalle de PR (diffs pintados solo al abrirlos) dejan de recalcular o pintar trabajo que no ha cambiado.
- Los formateadores de fecha `Intl` se reutilizan.
- El panel de la bandeja deja de cargar gráficos que no usa.
- Las animaciones de esqueleto y de progreso indeterminado pasan a `transform`.

**Backend**
- Avisos de presupuesto y bandeja: el gasto del mes y el de hoy se calculan una vez por refresco, no hasta cinco veces.
- Pull requests:
  - el origin de cada raíz se cachea;
  - los repos se descargan en paralelo, y también las peticiones del detalle de una PR;
  - se usan peticiones condicionales (ETag);
  - la caché de detalles tiene un límite y se comparte sin copias profundas.
- GitHub:
  - un único cliente HTTP compartido;
  - el llavero no se lee si no hay cuenta;
  - el avatar no se vuelve a descargar si no cambió.
- El pool de lectores entrega el primer lector que quede libre.
- La fusión de proyectos compara rutas con claves precalculadas.

Sin cambios visibles ni de API.

## Capabilities

### Modified Capabilities
- `rendimiento`: se añaden requisitos de trabajo acotado por aviso de datos, de peticiones a GitHub en paralelo, condicionales y con cachés acotadas, y de reutilización de resultados idénticos en la interfaz.

## Impact

- `src/lib/query.ts`, `src/lib/format.ts`, `src/app/`, `src/screens/` (overview, git), `src/components/` (charts, table), `src/styles/`.
- `src-tauri/src/alerts.rs`, `tray.rs`, `lib.rs`, `db.rs`, `commands.rs`, `git/origins.rs`, `github/` (http, pulls, mod), `project_merge.rs`, `project_path.rs`, `ingest/write.rs`, `pricing/http.rs`. Sin migraciones: el índice en `projects(repo_root)` se aplaza a la próxima migración que tenga que subir la versión del esquema por otro motivo, porque subirla ahora obligaría a reconstruir la caché de todos los usuarios para ganar poco en una tabla pequeña.
- Sin dependencias nuevas.
