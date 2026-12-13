# Tasks

Reglas para todo el cambio (no son tareas):
- TDD estricto en cada grupo: **rojo** (test que falla por la razón esperada) → **verde** (mínimo código) → **refactor** (SRP, nombres claros, regla del boy scout). Ningún código de producción sin un test fallando antes.
- Diseño de tests: particiones de equivalencia, valores límite, error guessing y golden para el parseo (HTML de contribuciones y JSON REST/GraphQL) con fixtures pequeños escritos a mano en `src-tauri/src/github/fixtures/` (usuario `octocat`, fechas de ejemplo, sin datos personales reales). Dobles: fakes primero (`FakeGithubHttp` con respuestas por `(método, URL)` y registro de peticiones, cabeceras y cuerpos; `MemoryCache` o `DiskCache` sobre `tempfile`; `now` fijo), después stubs, después spies. Sin red real salvo el `TcpListener` local del adaptador. Tests ligeros; una suite que se cuelga se corta.
- Mutation testing solo sobre el diff de cada grupo (`cargo mutants --in-diff`): > 95 % o justificar supervivientes; abortar si supera 3 minutos.
- Antes de cada commit: `cargo fmt` dentro de `src-tauri/` (el CI de Linux falla con cualquier diff de rustfmt); deben pasar `cargo test --workspace` y `cargo clippy --all-targets --workspace` sin avisos (desde `src-tauri/`), `npx vitest run`, `npx tsc -b` y `npm run build`.
- Commits pequeños en Conventional Commits en español (`feat(github): …`, `test(github): …`, `refactor(github): …`, `docs: …`), asunto < 72 caracteres, sin punto final. Sin push ni PR.
- No se commitean carpetas ignoradas por git ni `.claude/`, `.serena/`, `.mcp.json`, `apm.*` o `.gitignore`. No cambian `src-tauri/Cargo.toml`, `generate_handler!`, i18n, `tauri.conf.json` (CSP) ni el servidor MCP (`src-tauri/mcp/`), que no expone el perfil de GitHub. `src/lib/api.ts`, `src/dev/mock.ts` y `GithubPanel.tsx` cambian solo por el avatar (grupo 7A).
- El token de prueba es siempre `ghp_x`; ningún test usa un token real.

## 1. Módulo `github/` y puerto HTTP con fake

- [x] 1.1 Mover `src-tauri/src/github.rs` a `src-tauri/src/github/mod.rs` sin cambiar código (solo el comentario del módulo y el de `approximate`: «calendario reconstruido a partir de `data-level` sin token»); verificar `cargo test github::` en verde con los tests del contrato existentes
- [x] 1.2 Rojo: en `github/http.rs`, tests de `headers_for(url, token)` — `https://api.github.com/users/octocat` sin token → `User-Agent`, `Accept`, `X-GitHub-Api-Version` y sin `Authorization`; con `ghp_x` → además `Authorization: Bearer ghp_x`; `https://api.github.com/graphql` con token → `Authorization`; `https://github.com/users/octocat/contributions` con token → solo `User-Agent`; señuelos `https://api.github.com.evil.test/`, `http://api.github.com/` y `https://github.com/api.github.com/` con token → sin `Authorization`; y de `FakeGithubHttp` — respuesta por `(GET|POST, URL)`, petición no configurada → `NetError`, registro ordenado de método, URL, cabeceras y cuerpo; verificar que fallan por no compilar
- [x] 1.3 Verde: `HttpResponse`, `NetError`, `trait GithubHttp`, `headers_for` y `FakeGithubHttp` (`#[cfg(test)]`); verificar `cargo test github::http` en verde
- [x] 1.4 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): puerto HTTP con cabeceras por host y fake`

## 2. Adaptador `reqwest`

- [x] 2.1 Rojo: tests de `ReqwestGithubHttp` con `TcpListener` local de una respuesta (patrón de `pricing/http.rs`) — GET devuelve estado y cuerpo (200 y 404 sin error); las cabeceras pasadas llegan al servidor; POST envía el cuerpo y `Content-Type: application/json`; un 302 con `Location` se devuelve como estado 302 sin seguirlo; puerto sin servidor → `NetError`
- [x] 2.2 Verde: `ReqwestGithubHttp` con timeout 8 s, `redirect::Policy::none()` e `install_crypto_provider()` (pasa a `pub(crate)` en `pricing/http.rs`); errores de envío o lectura → `NetError` sin mensaje; verificar `cargo test github::http pricing::http` en verde y que `Cargo.toml` no cambia
- [x] 2.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): adaptador reqwest sin redirecciones`

## 3. Parseo de respuestas (golden)

- [x] 3.1 Rojo: `classify(status, body)` — 200 OK; 404 `NotFound`; 401 `Unauthorized`; 429 `RateLimited`; 403 con `API rate limit exceeded` y con `secondary rate limit` → `RateLimited`; 403 sin ese texto → «GitHub respondió 403»; 499/500/599/600 en los bordes de 5xx (`Transient` solo 500–599); 302 → «GitHub respondió 302»
- [x] 3.2 Rojo: golden JSON — `fixtures/user.json` → `login`, `name`, `bio`, `public_repos`, `followers`; `name`/`bio` `null` → `None`; JSON ilegible → «respuesta de GitHub no válida»; `fixtures/graphql-calendar.json` → días en orden de la respuesta; `fixtures/graphql-not-found.json` (`errors[0].type = NOT_FOUND`) → `NotFound`; `RATE_LIMITED` → `RateLimited`; otro tipo → «GitHub respondió con errores»; cuerpo GraphQL construido con `serde_json` igual a `{"query":"query($login:String!){user(login:$login){contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}","variables":{"login":"octocat"}}`
- [x] 3.3 Rojo: golden HTML — `fixtures/contributions-exact.html` (las dos celdas del ejemplo: `2026-12-03` id `contribution-day-component-3-48` nivel 3 tooltip «12 contributions on December 3rd.», `2026-12-04` id `contribution-day-component-4-48` nivel 0 tooltip «No contributions on December 4th.») → `[{2026-12-03, 12}, {2026-12-04, 0}]`, `approximate = false`; «1 contribution on …» → 1; «1,234 contributions on …» → 1234; atributos en otro orden; señuelos `data-id="…"` y `data-for="…"` que no deben confundirse con `id`/`for`; `<td>` sin la clase ignorada; `fixtures/contributions-missing-tooltip.html` → recuentos por `data-level` (0→0, 1→1, 2→4, 3→7, 4→11) y `approximate = true`; nivel 5 o ausente en modo aproximado → celda descartada; `data-date` inválida → celda descartada; `fixtures/contributions-empty.html` → «no se pudo leer el calendario de GitHub»
- [x] 3.4 Verde: `github/parse.rs` con `classify`, parseo de usuario y GraphQL (`serde`) y HTML con `str::find` (sin crates nuevos); verificar `cargo test github::parse` en verde
- [x] 3.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): parseo del perfil y del calendario`

## 4. Calendario y rachas

- [x] 4.1 Rojo: `normalize` — desordenado y duplicado (`12-04`, `12-03`, `12-04`) → dos días ascendentes; 370/371/372 días → 370/371/371 terminando en la fecha más reciente; vacío → vacío; `total_last_year` con 364/365/366 días de 1 → 364/365/365
- [x] 4.2 Rojo: rachas con la tabla de los specs — `3,0,2,5,1` → (3, 3); `2,4,1,0` → (3, 3); `1,0,0` → (0, 1); `0,0,0` → (0, 0); un día `5` → (1, 1); `0` solo → (0, 0); racha más larga en medio (`4,4,4,0,1`) → (1, 3); hueco de fechas entre dos días con contribuciones corta la racha; `days` vacío → (0, 0)
- [x] 4.3 Verde: `github/calendar.rs` con `chrono::NaiveDate`; verificar `cargo test github::calendar` en verde
- [x] 4.4 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): normalización del calendario y rachas`

## 5. Caché

- [x] 5.1 Rojo: `DiskCache` sobre `tempfile` — guardar y leer ida y vuelta (`{ login, fetchedAt, profile }`); sin archivo o JSON corrupto → `None`; escritura atómica (no queda `github-cache.json.tmp`); carpeta inexistente se crea; `remove_disk_cache(dir)` borra el archivo y no falla si no existe; `MemoryCache` guarda y lee sin tocar el disco
- [x] 5.2 Verde: `github/cache.rs` con `ProfileCache`, `CachedProfile`, `DiskCache`, `MemoryCache` (`global()` estático de proceso) y `remove_disk_cache`; `GithubProfile`/`ContributionDay` ganan `Deserialize` sin cambiar el test del contrato; verificar `cargo test github::cache` en verde
- [x] 5.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): caché del perfil en disco o en memoria`

## 6. Dominio `profile`: orquestación y política de caché

- [x] 6.1 Rojo: escenarios con `FakeGithubHttp`, `MemoryCache` y `now` fijo — sin usuario → `Ok(None)` y cero peticiones; usuario `octo/../x` y `-octo` → «usuario de GitHub no válido» y cero peticiones; sin token → GET perfil + GET contribuciones, perfil completo con rachas y `totalLastYear`, `stale = false`, `fetchedAt = now` y caché guardada; con `ghp_x` → GET perfil + POST GraphQL, ninguna petición a `github.com`, `Authorization` solo en `api.github.com`; perfil 404 → `not_found` sin pedir calendario
- [x] 6.2 Rojo: política de caché — caché de `octocat` con `now − 3 599 999` → devuelta sin peticiones; `now − 3 600 000` → nueva descarga y `fetchedAt = now`; `force = true` con caché fresca → descarga; caché de `OctoCat` vale para `octocat`; caché fresca de `hubot` → descarga y la sustituye; `NetError`, 500 y `rate_limited` con caché de 2 h → caché con `stale = true` y `fetchedAt` original; sin caché → `offline`/`offline`/`rate_limited`; 404 y 401 (perfil o GraphQL) con caché antigua → `not_found`/`unauthorized` sin usar la caché; fallo del calendario tras perfil correcto se trata igual que fallo del perfil; «GitHub respondió 302» no usa la caché
- [x] 6.3 Rojo: privacidad — tras descargas correctas y fallidas con `ghp_x`, el contenido de `github-cache.json` (`DiskCache` sobre `tempfile`) y el `to_string()` de cada error no contienen `ghp_x`; con un suscriptor `tracing_subscriber::fmt` a nivel `TRACE` y escritor en memoria (`tracing::subscriber::with_default`), la salida no contiene `ghp_x`
- [x] 6.4 Verde: `profile(http, cache, user, token, force, now)` y `GithubError` con `Display` exacto (`offline`, `not_found`, `unauthorized`, `rate_limited` o el mensaje); `settings::is_github_login` pasa a `pub(crate)` y se reutiliza; eliminar el stub `profile(force)` y su test; verificar `cargo test github::` en verde
- [x] 6.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): perfil con caché de una hora y modo sin conexión`

## 7. Comando Tauri y modo solo memoria

- [x] 7.1 Rojo: test de la función envoltorio del comando (`github_profile_for(settings, http, data_dir, now)` o equivalente) — `memory_only = true` usa `MemoryCache` y no crea `github-cache.json` en la carpeta temporal; `memory_only = false` lo crea; sin usuario → `Ok(None)`; error → cadena exacta `"offline"`; y test de `set_settings`/`cache_mode_change`: al pasar a memoria se llama a `remove_disk_cache` (archivo existente en `tempfile` borrado), al volver a disco no se borra
- [x] 7.2 Verde: `get_github_profile(force)` en `commands.rs` con `run_blocking`, `settings::load()`, `ReqwestGithubHttp`, `DiskCache`/`MemoryCache::global()` según `memory_only` y `db::data_dir()`, y `SystemClock.now_ms()`; `set_settings` borra `github-cache.json` al activar «Solo memoria»; verificar `cargo test --workspace`, que `generate_handler!` y `tauri.conf.json` no cambian (`git diff --stat`), `npx vitest run`, `npx tsc -b` y `npm run build`
- [x] 7.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): comando del perfil de GitHub real`

## 7A. Avatar del perfil

- [x] 7A.1 Rojo: `github/avatar.rs` — `base64` con los vectores RFC 4648 (`""`, `f`, `fo`, `foo`, `foob`, `fooba`, `foobar`) y bytes `0xfb 0xff` (`+/8=`); `avatar_request_url`: `https://avatars.githubusercontent.com/u/1?v=4` → `…?v=4&s=96`, sin `?` → `?s=96`, señuelos `https://avatars.githubusercontent.com.evil.test/`, `http://avatars.githubusercontent.com/`, `https://evil.test/a.png` → `None`; `to_data_url(status, content_type, bytes)`: 200 `image/png`/`image/jpeg`/`image/gif`/`image/webp` (y `IMAGE/PNG; charset=x`) → `data:…;base64,…`; `text/html`, `image/svg+xml`, sin tipo, 404, cuerpo vacío, 262 145 bytes → `None`; 262 144 bytes → `Some`
- [x] 7A.2 Rojo: puerto `get_bytes` en `FakeGithubHttp` y `ReqwestGithubHttp` (`TcpListener`: estado, `Content-Type` y bytes); dominio — perfil con avatar → `avatarDataUrl` correcto, petición del avatar sin `Authorization` con `ghp_x`; avatar 404/red/tipo/tamaño/host → perfil con `avatarDataUrl = null` y calendario intacto; caché guarda y devuelve el avatar; contrato JSON con `avatarDataUrl`
- [x] 7A.3 Verde: `avatar.rs`, `get_bytes`, `avatar_url` en el parseo REST, `avatar_data_url` en `GithubProfile`; verificar `cargo test github::` en verde
- [x] 7A.4 Rojo UI: `GithubPanel` con `avatarDataUrl` → `<img>` con ese `src` y `alt` = login; con `null` → identicon sin `<img>`; `avatarDataUrl` en `src/lib/api.ts` y en `src/dev/mock.ts` (data URL pequeño de ejemplo)
- [x] 7A.5 Verde UI: `<img className="gh-avatar">` redonda de 64 px; verificar `npx vitest run`, `npx tsc -b`, `npm run build`; comprobar que `tauri.conf.json` sigue con `"csp": null`
- [x] 7A.6 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commits `feat(github): avatar del perfil como data URL` y `feat(ui): avatar de GitHub en el panel del Resumen`

## 8. Documentación

- [x] 8.1 README: corregir las afirmaciones «la única petición de red es…» (líneas de introducción y «Qué es»); añadir o ampliar «Peticiones de red» con aviso de privacidad: si se configura GitHub, la app consulta `https://api.github.com/users/{usuario}`, `https://api.github.com/graphql` (solo con token), `https://github.com/users/{usuario}/contributions` (solo sin token) y la imagen de perfil en `https://avatars.githubusercontent.com/` (sin token); cuándo (al abrir el Resumen con usuario configurado, como mucho una vez por hora salvo «Reintentar»); qué se envía (usuario; token solo a `api.github.com`); dónde se cachea (`github-cache.json` en la carpeta de datos, o solo en memoria con «Solo memoria»); cómo desactivarlo (dejar vacío el usuario en Ajustes); y que el servidor MCP no expone el perfil de GitHub; verificar que las URLs coinciden con el código
- [x] 8.2 Wiki: `docs/wiki/Home.md` (misma corrección de «la única petición de red»), `docs/wiki/Funcionalidad.md` (panel de GitHub: datos, caché de 1 h, sin conexión, privacidad del token) y `docs/wiki/Arquitectura.md` (módulo `github/`: puerto `GithubHttp`, adaptador `ReqwestGithubHttp`, `ProfileCache`); verificar nombres y enlaces
- [x] 8.3 Commit `docs: peticiones a GitHub y privacidad del token`

## 9. Verificación final

- [x] 9.1 Desde `src-tauri/`: `cargo fmt --check` sin diff, `cargo test --workspace` y `cargo clippy --all-targets --workspace` sin avisos; desde la raíz: `npx vitest run`, `npx tsc -b`, `npm run build`
- [x] 9.2 `git diff main --stat` no incluye `src-tauri/Cargo.toml`, `tauri.conf.json`, `src-tauri/mcp/` ni i18n, y de la UI solo `GithubPanel.tsx`, su test, `api.ts`, `mock.ts` y el CSS del avatar; `grep -rn "ghp_" src-tauri/src` solo aparece en tests; `openspec validate backend-github --strict` pasa
- [ ] 9.3 Prueba manual con la app (`npm run tauri dev`): con un usuario público el panel muestra perfil, calendario y rachas; reabrir el Resumen antes de 1 h no hace peticiones; sin red y con caché muestra «Sin conexión · actualizado hace …»; usuario inexistente muestra «No existe el usuario @… en GitHub»
  - Pendiente del usuario: no se ejecutó con la app real para no consultar GitHub con su cuenta. Cubierto mientras tanto por los tests de dominio (caché de 1 h sin peticiones, «Sin conexión» con caché antigua, `not_found`), el test `#[ignore]` contra `octocat` y la comprobación de la interfaz en Chrome headless con la respuesta sustituida.

## Workflow follow-up

- Archivar este cambio después del cambio del nuevo frontend, que crea la capacidad `perfil-github`.
