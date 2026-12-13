# Proposal

## Why

El panel de GitHub del Resumen ya existe en la interfaz, pero el comando `get_github_profile` es un stub que siempre devuelve `null`, así que el panel nunca muestra datos aunque haya cuenta configurada. Este cambio implementa el backend real: perfil público, calendario de contribuciones y rachas del usuario configurado, con una caché de 1 h para no depender de la red en cada apertura del Resumen.

## What Changes

- `get_github_profile({ force })` deja de devolver siempre `null`: con usuario configurado descarga el perfil (`GET https://api.github.com/users/{usuario}`) y el calendario de contribuciones del último año, y devuelve un `GithubProfile` con el contrato ya publicado (sin cambiar ningún campo ni los códigos de error `offline`, `not_found`, `unauthorized`, `rate_limited`).
- Calendario con token por GraphQL (`POST https://api.github.com/graphql`, `contributionsCollection`, cifras exactas); sin token, por la página pública `https://github.com/users/{usuario}/contributions` (recuentos de los tooltips; si faltan, aproximados a partir de `data-level` con `approximate = true`).
- Rachas actual y máxima y total del último año calculados en local.
- Caché `github-cache.json` junto a `pricing-cache.json`, válida 1 h; con «Solo memoria», la caché vive solo en memoria del proceso y el archivo en disco se borra al activar la opción. Sin red, 5xx o límite de peticiones se sirve la caché anterior con `stale = true`.
- Seguridad: el usuario se valida antes de construir URLs; el token solo se envía a `https://api.github.com/` y nunca aparece en logs, caché ni mensajes de error; sin seguir redirecciones; solo se contacta `api.github.com` y `github.com`, y solo cuando la interfaz pide el perfil.
- Avatar: no se descarga. El contrato no tiene campo de avatar y la interfaz ya dibuja un identicon local; descargarlo añadiría un tercer host (`avatars.githubusercontent.com`) y un cambio de contrato. La CSP de la app no cambia.
- README y wiki: las afirmaciones «la única petición de red es…» se corrigen y se documentan las peticiones a GitHub (qué, cuándo, qué se envía, dónde se cachea y cómo desactivarlo).
- Fuera de alcance: cambios de UI, i18n o contrato; OAuth o llavero; validación del token al guardar; repos privados u organizaciones; refresco en segundo plano; exponer el perfil de GitHub por el servidor MCP.

## Capabilities

### New Capabilities
- Ninguna. La capacidad `perfil-github` la introduce el cambio del nuevo frontend (implementado, pendiente de archivar); este cambio la amplía.

### Modified Capabilities
- `perfil-github`: se retira el requisito del perfil vacío provisional y se añaden los requisitos de descarga del perfil y del calendario, normalización, rachas, caché y modo sin conexión, errores, seguridad del token y privacidad de red.

## Impact

- Código Rust: `src-tauri/src/github.rs` pasa a módulo `src-tauri/src/github/` (dominio, puerto HTTP con adaptador `reqwest` y fake, parseo, calendario, caché); `commands.rs` (`get_github_profile` ejecuta el dominio en un hilo bloqueante; `set_settings` borra `github-cache.json` al activar «Solo memoria»); `pricing/http.rs` expone su instalación del proveedor criptográfico para reutilizarla; `settings.rs` expone la validación del login.
- Sin cambios en `generate_handler!`, `src/lib/api.ts`, la UI, i18n, `src/dev/mock.ts`, la CSP (`tauri.conf.json`) ni el servidor MCP.
- Dependencias: ninguna nueva; `reqwest` (blocking, rustls), `serde_json`, `chrono`, `tempfile` (dev) ya están presentes.
- Red: nuevas peticiones a `api.github.com` y `github.com`, solo con usuario configurado.
- Documentación: `README.md`, `docs/wiki/Home.md`, `docs/wiki/Funcionalidad.md`, `docs/wiki/Arquitectura.md`.
