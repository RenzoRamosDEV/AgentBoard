# Tasks

Reglas para todo el cambio (no son tareas):
- TDD estricto en cada grupo: **rojo** (test que falla por la razón esperada) → **verde** (mínimo código) → **refactor** (SRP, nombres claros, regla del boy scout). Ningún código de producción sin un test fallando antes.
- Diseño de tests: particiones de equivalencia, valores límite, error guessing y golden para JSON de GitHub con fixtures pequeños escritos a mano en `src-tauri/src/github/fixtures/` (usuario `octocat`, id `583231`, sin datos personales reales). Dobles: fakes primero (`FakeGithubHttp`, `MemorySecretStore`, `FakeLoginClock`, `FakeGit`, `MemoryCache`/`DiskCache` sobre `tempfile`), después stubs, después spies. Ninguna petición real a GitHub en tests; el único test contra endpoints públicos sin autenticación queda `#[ignore]`. Tests ligeros; una suite que se cuelga se corta.
- Mutation testing solo sobre el diff de cada grupo (`cargo mutants --in-diff`; Stryker en TS si aplica): > 95 % o justificar supervivientes; abortar si supera 3 minutos.
- Antes de cada commit: `cargo fmt` dentro de `src-tauri/` (el CI de Linux falla con cualquier diff de rustfmt); deben pasar `cargo test --workspace` y `cargo clippy --all-targets --workspace` sin avisos (desde `src-tauri/`), `npx vitest run`, `npx tsc -b` y `npm run build`.
- Commits pequeños en Conventional Commits en español, asunto < 72 caracteres, imperativo, sin punto final. Sin push ni PR.
- No se commitean carpetas ignoradas por git ni `.claude/`, `.serena/`, `.mcp.json`, `apm.*` o `.gitignore`. `src-tauri/Cargo.toml` (y `Cargo.lock`) solo se commitean con las líneas de las dependencias nuevas (`keyring`, `tauri-plugin-opener`).
- Tokens de prueba siempre `gho_x` / `ghp_x`; `device_code` de prueba `d1`.

## 1. Dependencias y CI

- [x] 1.1 Añadir `keyring` 3 con features `apple-native`, `windows-native`, `sync-secret-service`, `crypto-rust` y `default-features = false`, y `tauri-plugin-opener = "2"` a `src-tauri/Cargo.toml`; verificar `cargo build --workspace` desde `src-tauri/` y que el diff de `Cargo.toml` son solo esas líneas
- [x] 1.2 Añadir `libdbus-1-dev` a los `apt-get install` de `.github/workflows/ci.yml` y `release.yml`; verificar con `git diff` que solo cambia esa lista
- [x] 1.3 Commit `build(deps): añadir keyring y tauri-plugin-opener`

## 2. Puerto de secretos

- [x] 2.1 Rojo: en `github/secrets.rs`, tests de `MemorySecretStore` — `get` sin entrada → `Ok(None)`; `set` y `get` → valor; `delete` sin entrada → `Ok(())`; modo «falla» → `SecretError` en `get`/`set`/`delete`; `format!("{:?}", SecretError)` no contiene el valor; verificar que fallan por no compilar
- [x] 2.2 Verde: `trait SecretStore`, `SecretError` sin mensaje, `MemorySecretStore` (`#[cfg(test)]`) y `KeyringStore` (`service = "dev.renzoramos.agentboard"`, `user = "github"`, `NoEntry` → `None`); test `#[ignore]` de ida y vuelta con el almacén real que comprueba que no es el simulado; verificar `cargo test github::secrets`
- [x] 2.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): puerto del almacén de credenciales del sistema`

## 3. Reloj cancelable

- [x] 3.1 Rojo: en `github/clock.rs`, tests de `Cancel` y `FakeLoginClock` — `wait(5000)` avanza `now_ms` 5000 y devuelve `Elapsed`; con `Cancel` ya activado devuelve `Cancelled` sin avanzar; registra las esperas en orden; `SystemLoginClock::wait` con `Cancel` activado desde otro hilo vuelve en < 200 ms aunque pida 10 s
- [x] 3.2 Verde: `trait LoginClock`, `Cancel` (`Mutex<bool>` + `Condvar`), `SystemLoginClock` y `FakeLoginClock`; verificar `cargo test github::clock`
- [x] 3.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): reloj cancelable para el inicio de sesión`

## 4. Device Flow (dominio)

- [x] 4.1 Rojo: `headers_for` — `https://github.com/login/device/code` y `/login/oauth/access_token` con token → `User-Agent` y `Accept: application/json`, sin `Authorization`; señuelos `https://github.com/loginx/` y `https://github.com.evil.test/login/` → solo `User-Agent`; casos existentes de `api.github.com` intactos
- [x] 4.2 Rojo: `device::request_code` con fixtures golden — cuerpo enviado `{"client_id":"Ov23libfMjeskbWAXMVm","scope":"read:user user:email"}`; 200 → `user_code`, `verification_uri`, `expires_at = now + expires_in·1000`, `interval`; `verification_uri` distinta de `https://github.com/login/device` → `unexpected`; red o 5xx → `offline`; JSON ilegible → `unexpected`
- [x] 4.3 Rojo: `device::poll` con `FakeLoginClock` y escenarios de la spec — pendiente y autorizado (peticiones en `T+5 s`, `T+10 s`); `slow_down` (`T+5`, `T+15`, `T+25`); `slow_down` dos veces acumula +10; `expired_token` y `access_denied`; caducidad sin sondear en `T+expires_in` (bordes `expires_at − 1`, `expires_at`); fallos de red 1, 2 aislados → sigue; 3 consecutivos → `offline` tras la quinta petición; error desconocido → `unexpected`; `Cancel` durante la espera → `cancelled` sin más peticiones; cuerpo con `grant_type` de Device Flow y sin secreto de cliente
- [x] 4.4 Verde: `github/device.rs` con `CLIENT_ID` (D2), `LoginError` (`expired`, `denied`, `offline`, `cancelled`, `unauthorized`, `keychain`, `unexpected`, `Display` en snake_case) y fixtures `device-code.json`, `token-*.json`; verificar `cargo test github::device github::http`
- [x] 4.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): flujo de dispositivo de OAuth con sondeo cancelable`

## 5. Identidad de la cuenta

- [x] 5.1 Rojo: `identity::fetch` con golden `user.json` y `user-emails.json` — emails verificados en minúsculas + noreply `583231+octocat@users.noreply.github.com`, sin duplicados, ordenados; no verificados excluidos; `/user/emails` 403 y 404 → `email` público de `/user` + noreply; sin `email` público → solo noreply; `/user` 401 → `unauthorized`; red/5xx → `offline`; login no válido según `is_github_login` → `unexpected`; ambas peticiones llevan `Authorization: Bearer gho_x`
- [x] 5.2 Verde: `github/identity.rs`; verificar `cargo test github::identity`
- [x] 5.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): identidad y emails verificados de la cuenta`

## 6. Ajustes y migración del token

- [x] 6.1 Rojo: en `settings.rs` — archivo antiguo sin `githubEmails` → `[]`; archivo con `githubToken` se lee sin error; guardar nunca escribe `githubToken` (golden del JSON guardado); `githubEmails` hace ida y vuelta; `Debug` no contiene el token
- [x] 6.2 Rojo: `account::migrate_plaintext_token` sobre `tempfile` y `MemorySecretStore` — token antiguo → almacén con `ghp_x`, archivo sin `githubToken` y resto de valores iguales; almacén que falla → archivo sin `ghp_x`, almacén vacío, aviso registrado sin el token (capturando `tracing`); sin `githubToken` → archivo sin tocar (fecha de modificación igual); segunda ejecución idempotente
- [x] 6.3 Rojo: `set_settings` conserva `githubUser` y `githubEmails` del archivo aunque la interfaz envíe `null`/`[]` (escenario «Guardar otro ajuste»)
- [x] 6.4 Verde: `github_emails` con `serde(default)`, `github_token` con `skip_serializing`, `account::migrate_plaintext_token` llamado en el arranque de `lib.rs`, `set_settings` que preserva los campos de cuenta; verificar `cargo test settings github::account commands`
- [x] 6.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(ajustes): mover el token de GitHub al almacén del sistema`

## 7. Casos de uso de la cuenta

- [ ] 7.1 Rojo: `account::complete_login` — identidad correcta → token en almacén, `githubUser`/`githubEmails` guardados, `settings.json` sin `gho_x`; almacén que falla → `keychain`, ajustes sin cambios; identidad `unauthorized`/`offline` → mismo error, nada guardado
- [ ] 7.2 Rojo: `account::account_status` — sin token → desconectada aunque haya `githubUser`; token + emails → conectada sin red; token sin emails → completa identidad y guarda; fallo al completar → conectada con emails vacíos; almacén que falla en `get` → desconectada
- [ ] 7.3 Rojo: `account::logout` — borra token, vacía `githubUser`/`githubEmails`, borra `github-cache.json` y `MemoryCache`, devuelve `https://github.com/settings/connections/applications/Ov23libfMjeskbWAXMVm`; `delete` que falla → `keychain` y ajustes intactos
- [ ] 7.4 Rojo: test de secretos — con `tracing` capturado al nivel `trace`, un login completo, uno fallido y un logout no dejan `gho_x` ni `d1` en registros, archivos de la carpeta de datos ni errores
- [ ] 7.5 Verde: `github/account.rs`; verificar `cargo test github::account`
- [ ] 7.6 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): conectar, consultar y desconectar la cuenta`

## 8. Perfil autenticado

- [ ] 8.1 Rojo: adaptar los tests de `github::profile` — sin cuenta o `githubUser` sin token → `None` sin red; con cuenta pide `https://api.github.com/user` (ninguna URL con el login) y GraphQL con cuerpo golden de `viewer` sin variables; ninguna petición a `https://github.com/users/`; avatar sin `Authorization`; caché por login sin cambios; token fuera de registros, caché y errores
- [ ] 8.2 Verde: `profile(http, cache, account, force, now)`; `get_github_profile` obtiene el token de `KeyringStore`; eliminar parseo HTML, tabla `data-level`, fixtures `contributions-*.html` y tests asociados; verificar `cargo test github commands`
- [ ] 8.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): perfil y calendario con la cuenta conectada`

## 9. Comandos Tauri

- [ ] 9.1 Rojo: tests de las funciones `*_for` de los comandos con fakes — `github_login_start` guarda la sesión y cancela la anterior (la espera anterior termina en `cancelled`); `github_login_wait` sin sesión → `unexpected`; `github_login_cancel` sin sesión no falla; la respuesta de `start` no contiene `d1`; `github_open` solo acepta `device` y `revoke` y resuelve las URLs fijas
- [ ] 9.2 Verde: `LoginSession` en `AppState`, comandos `github_login_start`, `github_login_wait` (`spawn_blocking`), `github_login_cancel`, `github_account`, `github_logout`, `github_open` (con `tauri-plugin-opener` desde Rust; sin cambiar la capability `default`), registro en `generate_handler!` y del plugin en `lib.rs`; verificar `cargo test commands` y `cargo build`
- [ ] 9.3 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(github): comandos de inicio de sesión con GitHub`

## 10. Git con commits propios

- [ ] 10.1 Rojo: en `git/repo.rs` y `git/overview_tests.rs` — commits filtrados por `githubEmails` sin distinguir mayúsculas; noreply cuenta; `user.email` del repo ignorado y ya no se invoca `config user.email`; rama con sesiones y sin commits propios oculta y fuera de KPIs; `own_emails` vacío → resumen vacío sin ninguna invocación de git; rendimiento (10 repos, 5 000 commits) sigue < 500 ms y dentro del límite de invocaciones
- [ ] 10.2 Verde: `git::overview(…, own_emails, …)`, `own_commits` por conjunto, tabla con `commits > 0`; `get_git_overview` pasa `settings::load().github_emails`; verificar `cargo test git commands`
- [ ] 10.3 Rojo: en `src-tauri/mcp/` — `get_git_overview` con `githubEmails` en un `settings.json` temporal cuenta solo esos commits; sin emails → error «Conecta tu cuenta de GitHub en AgentBoard para ver el resumen de Git» sin lanzar git; el crate MCP no referencia `github::secrets` (test de búsqueda en el fuente o revisión en la tarea)
- [ ] 10.4 Verde: MCP lee los emails de los ajustes; actualizar la descripción de la herramienta y `docs/wiki/Servidor-MCP.md`; verificar `cargo test --workspace`
- [ ] 10.5 Refactor + mutantes sobre el diff; `cargo fmt`, clippy; commit `feat(git): contar solo los commits de la cuenta de GitHub`
- [ ] 10.6 Arreglo (petición del usuario): en Git, el nombre del proyecto de la tabla de ramas y de «Últimos commits» es el nombre de la carpeta raíz del repo (`basename` de `git rev-parse --show-toplevel` con su grafía original), no el de la primera subcarpeta/proyecto visto (p. ej. «AgentBoard» y no «src-tauri»); rojo con `FakeGit` (dos proyectos, raíz y subcarpeta, mismo toplevel) → verde; commit `fix(git): nombrar el proyecto por la carpeta raíz del repo`
- [ ] 10.7 Arreglo (petición del usuario): gráfico «Commits por día y gasto en IA» con un solo día — barra con ancho máximo centrada en su hueco y serie de gasto de un punto visible como marcador; comprobar con 2–3 días; rojo → verde; commit `fix(ui): barras acotadas y punto visible con un solo día en Git`

## 11. Interfaz: API y estados de la cuenta

- [ ] 11.1 Rojo: tests de `src/lib/api.ts` y `src/dev/mock.ts` — tipos `GithubAccount`, `DeviceCode`, `Settings` sin `githubToken` y con `githubEmails`; funciones `githubLoginStart/Wait/Cancel`, `githubAccount`, `githubLogout`, `githubOpen` invocan los comandos correctos; verificar `npx vitest run src/lib` en rojo
- [ ] 11.2 Rojo: `src/screens/settings/githubAccount.ts` — reductor: desconectado → esperando al recibir código; esperando → conectado; esperando → error por tipo; `cancelled` → desconectado; «Reintentar» → esperando; `formatCountdown` con bordes 0, 59 999, 60 000, 899 000 ms (`00:00`, `00:59`, `01:00`, `14:59`) y negativos → `00:00`
- [ ] 11.3 Verde: API, mock y reductor; verificar `npx vitest run src/lib src/screens/settings` y `npx tsc -b`
- [ ] 11.4 Refactor; commit `feat(ui): API y estados de la cuenta de GitHub`

## 12. Interfaz: sección de Ajustes, panel y Git

- [ ] 12.1 Rojo: `Settings.test.tsx` — sin campos de usuario/token; «Conectar con GitHub» muestra el código, «Copiar» escribe en el portapapeles y muestra «Copiado», «Abrir GitHub» llama a `githubOpen("device")`, la cuenta atrás muestra `13:59` tras 61 s (temporizadores falsos), «Cancelar» vuelve a desconectado; errores `expired`, `denied`, `offline`, `keychain`, otro con «Reintentar»; conectado con avatar, nombre, `@login` y «Desconectar», que muestra el enlace de revocación
- [ ] 12.2 Rojo: panel del Resumen y `Git.test.tsx` — sin cuenta (`githubAccount` → `null`) el panel muestra «Conecta GitHub» y Git «Conecta tu cuenta de GitHub» sin pedir el resumen; `unauthorized` muestra «GitHub ha rechazado la conexión. Vuelve a conectar tu cuenta.» con «Ir a Ajustes»
- [ ] 12.3a Rojo: el icono `GithubMark` (`aria-hidden="true"`, `fill="currentColor"`, `viewBox="0 0 16 16"`, 16 px por defecto) aparece en el botón «Conectar con GitHub», en el panel desconectado del Resumen, en el estado vacío de Git y junto a `@login` (añadido a petición del usuario, ver D9)
- [ ] 12.3 Verde: `GithubAccountSection.tsx` en Ajustes, panel y `Git.tsx` dependientes de `githubAccount()`; textos nuevos en `src/lib/i18n.ts` en es/en/pt/fr (test de que todas las claves nuevas tienen las cuatro traducciones); verificar `npx vitest run`, `npx tsc -b`, `npm run build`
- [ ] 12.4 Refactor; commit `feat(ui): conectar la cuenta de GitHub desde Ajustes`

## 13. Documentación

- [ ] 13.1 README: «Peticiones de red» con `https://github.com/login/device/code`, `https://github.com/login/oauth/access_token`, `https://api.github.com/user`, `/user/emails`, `/graphql` y el avatar; quitar `/users/{usuario}` y la página de contribuciones; el token vive en el almacén de credenciales del sistema y nunca en `settings.json`; cómo desconectar y revocar; requisito de Secret Service en Linux; la sección Git cuenta solo commits de los emails de la cuenta. Actualizar `docs/wiki/Funcionalidad.md` y `docs/wiki/Arquitectura.md`; verificar que ningún documento menciona `githubToken` ni el token personal manual
- [ ] 13.2 Commit `docs: conexión con GitHub y almacén de credenciales`

## 14. Verificación integrada

- [ ] 14.1 En local con la app (`npm run tauri dev`): conectar con una cuenta real, comprobar el token en el almacén del sistema y su ausencia en `settings.json`, el panel con contribuciones, Git solo con commits propios, desconectar y que desaparecen token, ajustes de cuenta y `github-cache.json`
- [ ] 14.2 Migración manual: `settings.json` con `githubToken` antiguo → tras arrancar, el token está en el almacén y el campo ya no existe
- [ ] 14.3 Ejecutar el test `#[ignore]` del almacén real y el de endpoints públicos sin autenticación; verificar que pasan

## Workflow follow-up

- Archivar `backend-github`, `backend-git` y `nuevo-frontend` antes que este cambio (las deltas MODIFIED de `perfil-github` y `coste-git` necesitan esos specs principales).
- Archivar `login-github` tras la revisión.
