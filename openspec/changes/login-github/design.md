# Design

## Context

- Motivación y alcance: ver proposal.md. Requisitos: `specs/cuenta-github`, `specs/perfil-github`, `specs/coste-git`.
- `src-tauri/src/github/` ya tiene el puerto `GithubHttp` (`get`, `post_json`, `get_bytes`), `ReqwestGithubHttp` (blocking, rustls, 8 s, sin redirecciones), `FakeGithubHttp`, `headers_for(url, token)` (token solo con prefijo `https://api.github.com/`), `ProfileCache` (`DiskCache`/`MemoryCache`), `remove_disk_cache` y la función de dominio `profile(http, cache, user, token, force, now)`.
- `settings.rs`: `github_user`, `github_token` en texto plano, `Debug` que enmascara el token, `is_github_login`. `set_settings` guarda el `Settings` completo que envía la interfaz.
- `git/repo.rs` filtra commits con `git config user.email` de cada repo (`own_commits`); `git::overview(conn, git, filter, tz, now)` lo usan la app y el MCP (`src-tauri/mcp/src/main.rs`).
- No hay plugin para abrir URLs (`tauri-plugin-notification`, `-updater`, `-process`); la capability `default` no concede permisos de apertura.
- CI Linux instala `libwebkit2gtk-4.1-dev …` pero no `libdbus-1-dev`.
- Orden de archivo: `perfil-github` y `coste-git` aún no están en `openspec/specs/` (los crean `backend-github`, `backend-git` y `nuevo-frontend`). Este cambio MUST archivarse después de esos tres; `openspec validate` ya avisa de ello.

## Goals / Non-Goals

**Goals:**
- Dominio del Device Flow puro y testeable sin red ni reloj real: HTTP, almacén de secretos y reloj inyectados.
- Un único dueño de los campos de cuenta en `settings.json` (los comandos de cuenta), nunca la interfaz.
- El MCP sigue sin acceso a secretos.

**Non-Goals:**
- Detectar la revocación del token en segundo plano (se descubre con un 401 al pedir el perfil).
- Refrescar `githubEmails` periódicamente (se completa al conectar o si está vacío; el usuario reconecta para refrescar).
- Feature flags para compilar el MCP sin `keyring` (el binario lo enlaza pero nunca lo llama).

## Decisions

### D1. Submódulos nuevos en `github/`

| Archivo | Responsabilidad |
| --- | --- |
| `device.rs` | Dominio puro del Device Flow: pedir código, sondear, clasificar respuestas (`authorization_pending`, `slow_down`, `expired_token`, `access_denied`), fallos consecutivos |
| `identity.rs` | `/user` + `/user/emails` → `Identity { login, emails }` (verificados, minúsculas, noreply, sin duplicados, ordenados) |
| `secrets.rs` | Puerto `SecretStore { get, set, delete }`, adaptador `KeyringStore`, fake `MemorySecretStore` (con modo «falla») |
| `account.rs` | Casos de uso: `complete_login`, `account_status`, `logout`, `migrate_plaintext_token`; orquestan identidad, almacén y ajustes |
| `clock.rs` | Puerto `LoginClock { now_ms(); wait(ms, &Cancel) -> Waited }` con `SystemLoginClock` (Condvar con timeout) y `FakeLoginClock` (avanza el tiempo al esperar, registra esperas) |

`parse.rs` pierde el parseo HTML (`contributions-*.html` y sus tests) y `calendar.rs` la tabla `data-level`; se elimina el código muerto (YAGNI). `mod.rs::profile` pasa a `profile(http, cache, account: Option<&Account>, force, now)` con `Account { login, token }`: `/user` en lugar de `/users/{u}` y consulta GraphQL `query{viewer{contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}` sin variables.

- Alternativa: un módulo `auth/` hermano de `github/`. Descartada: comparte puerto HTTP, cabeceras y errores; separarlo duplicaría o crearía dependencia cruzada.

### D2. `client_id` como constante

`const CLIENT_ID: &str = match option_env!("AGENTBOARD_GITHUB_CLIENT_ID") { Some(id) => id, None => "Ov23libfMjeskbWAXMVm" };` en `device.rs`. Es público por diseño en Device Flow; no hay secreto de cliente. La URL de revocación se deriva de la misma constante.

### D3. Cabeceras para `github.com/login/`

`headers_for` añade la rama `https://github.com/login/` → `Accept: application/json` (sin `Authorization`, aunque se pase token). Las peticiones de Device Flow usan `post_json` con cuerpo JSON (GitHub acepta JSON con ese `Accept`); no hace falta un `post_form` nuevo. Las respuestas de error del endpoint de token llegan con estado 200 y campo `error`, así que `device.rs` clasifica por cuerpo, no por estado.

### D4. Espera bloqueante cancelable en lugar de eventos

Comandos Tauri:

| Comando | Devuelve |
| --- | --- |
| `github_login_start()` | `{ userCode, verificationUri, expiresAt }`; cancela cualquier inicio previo |
| `github_login_wait()` | `GithubAccount` o error `expired` / `denied` / `offline` / `cancelled` / `unauthorized` / `keychain` / `unexpected` |
| `github_login_cancel()` | `()` |
| `github_account()` | `GithubAccount \| null` (`{ login, emails }`) |
| `github_logout()` | `{ revokeUrl }` o error `keychain` |
| `github_open(target)` | abre `device` (`https://github.com/login/device`) o `revoke` |

`AppState` guarda `Mutex<Option<LoginSession { device_code, interval, expires_at, cancel: Arc<Cancel> }>>`. `github_login_wait` corre en `spawn_blocking` y llama a `device::poll(http, clock, &session)`; `Cancel` es `Mutex<bool> + Condvar` para que `wait` despierte al cancelar sin esperar al intervalo.

- Alternativa: hilo de fondo que emite eventos `github-login`. Descartada: añade suscripción/limpieza de listeners en React y estado de evento a testear; la promesa de `wait` ya modela «una espera que termina con resultado o error».
- Alternativa: la interfaz llama a `github_login_poll` en cada intervalo. Descartada: el intervalo y `slow_down` acabarían en TypeScript con `setTimeout`, y el reloj falso se partiría entre dos lenguajes.

### D5. Almacén de secretos: crate `keyring`

`keyring = { version = "3", default-features = false, features = ["apple-native", "windows-native", "sync-secret-service", "crypto-rust"] }`. Entrada `service = "dev.renzoramos.agentboard"` (identificador de la app), `user = "github"`.

- Por qué: una API para los tres almacenes nativos; sin features `keyring` 3 cae en un almacén simulado en memoria, por eso las features son explícitas y un test de integración `#[ignore]` lo comprueba en local.
- `crypto-rust` evita OpenSSL en Linux; `sync-secret-service` exige `libdbus-1-dev` en el CI de Linux (se añade a `ci.yml` y `release.yml`).
- Alternativas: `tauri-plugin-stronghold` (bóveda propia con contraseña: no es el almacén del sistema y obliga a gestionar una clave); cifrar en `settings.json` con clave derivada de la máquina (la clave vive junto al dato, protección ilusoria); crates por plataforma (`windows`, `security-framework`, `secret-service`) a mano (tres adaptadores que mantener).
- Errores del adaptador → `SecretError` sin mensaje (no filtra el valor); `get` con `NoEntry` → `Ok(None)`.

### D6. Abrir URLs: `tauri-plugin-opener` solo desde Rust

`tauri-plugin-opener = "2"` registrado en `lib.rs`; el comando `github_open(target)` llama a `OpenerExt::opener().open_url(...)` con una de dos URLs fijas. La interfaz no recibe permisos de `opener` (la capability `default` no cambia) ni se añade el paquete npm.

- Por qué: la URL de verificación debe abrirse en el navegador del sistema (donde el usuario ya tiene sesión en GitHub), y limitarlo a dos URLs fijas en Rust impide que la webview abra URLs arbitrarias.
- Alternativa: solo mostrar la URL con botón «Copiar». Descartada como única vía por fricción; se mantiene «Copiar» para el código.
- `verification_uri` recibida MUST ser exactamente `https://github.com/login/device`; si no, error `unexpected` (spec «URL de verificación inesperada»).

### D7. Ajustes: campos de cuenta propiedad del backend

`Settings` gana `github_emails: Vec<String>` (`serde(default)`); `github_token` pasa a `#[serde(default, skip_serializing)]` (se lee para migrar, nunca se escribe). `set_settings` copia `github_user` y `github_emails` del archivo actual sobre lo recibido antes de guardar, así la interfaz no puede pisarlos. TS `Settings`: quita `githubToken`, añade `githubEmails: string[]`.

Migración en el arranque (`lib.rs`, antes de servir comandos): `account::migrate_plaintext_token(store, settings_path)`; idempotente; si el almacén falla, se borra el campo igualmente y se registra `warn!` sin valor (spec «Migración sin almacén»). Un `githubUser` sin token no se borra del archivo: `account_status` lo trata como desconectado y la próxima conexión lo sobrescribe.

### D8. Git: emails inyectados en lugar de `user.email`

`git::overview(conn, git, filter, own_emails: &[String], tz, now)`; con `own_emails` vacío devuelve `GitOverview::empty()` sin lanzar git. `repo::read` deja de invocar `config user.email` (una invocación menos por repo; el límite de rendimiento sigue cumpliéndose) y `own_commits` filtra por pertenencia al conjunto (minúsculas). La tabla de ramas exige `commits > 0`. La app pasa `settings::load().github_emails`; el MCP hace lo mismo y, con lista vacía, devuelve el error de la spec. El MCP no importa `github::secrets`.

### D9. Interfaz

- `src/screens/settings/githubAccount.ts`: reductor puro de estados (`disconnected`, `waiting{code, uri, expiresAt}`, `connected{login}`, `error{kind}`) y `formatCountdown(ms)`; `GithubAccountSection.tsx` lo pinta. El estado conectado reutiliza `get_github_profile` (caché de 1 h) para avatar y nombre; sin perfil, identicon + login.
- `Git.tsx` y el panel del Resumen pasan a depender de `github_account()` (no de `settings.githubUser`).
- `navigator.clipboard.writeText` para «Copiar»; la cuenta atrás con `setInterval` de 1 s (tests con temporizadores falsos de Vitest).
- Icono de GitHub (añadido a petición del usuario): componente `GithubMark` con SVG en línea (`viewBox="0 0 16 16"`, trazado oficial del Octicon `mark-github`, `fill="currentColor"` para que se vea en el tema oscuro, `aria-hidden="true"`, tamaño por prop con 16 px por defecto), delante del texto con 8 px de separación y centrado vertical, en el botón «Conectar con GitHub» de Ajustes, el estado desconectado del panel del Resumen («Conectar GitHub»), el estado vacío de Git («Conecta tu cuenta de GitHub») y junto a `@login` en el estado conectado. Sin copiar archivos de imagen al repositorio.

## Risks / Trade-offs

- [Linux sin Secret Service activo (sesiones sin gnome-keyring/kwallet)] → error `keychain` claro; no hay alternativa en texto plano por decisión. Documentado en README.
- [Dependencia `libdbus` en Linux] → paquete en CI; los usuarios de escritorio ya lo tienen.
- [Migración destructiva si el almacén falla] → el token antiguo se pierde; el usuario reconecta en un clic. Se prioriza no dejar secretos en disco.
- [Token sin caducidad] → «Desconectar» lo borra localmente y ofrece el enlace de revocación; la app no puede revocarlo sin secreto de cliente.
- [Emails desactualizados si el usuario añade un email en GitHub] → reconectar los refresca; fuera de alcance refrescar en segundo plano.
- [Commits con emails no vinculados a GitHub dejan de contar] → cambio de comportamiento intencionado (spec `coste-git`); documentado.
- [`keyring` 3 sin features usa un almacén simulado] → features explícitas y test `#[ignore]` de ida y vuelta en el almacén real.
- [Orden de archivo de los cambios] → archivar `backend-github`, `backend-git` y `nuevo-frontend` antes que este.

## Migration Plan

1. Al arrancar la nueva versión: token en texto plano → almacén, campo eliminado de `settings.json`.
2. Usuarios con solo `githubUser` (sin token) quedan desconectados; el panel y Git piden conectar.
3. Rollback: una versión anterior lee el `settings.json` nuevo sin error (campos desconocidos ignorados, `githubToken` ausente = sin token) y vuelve al modo anónimo con `githubUser`. El token del almacén queda huérfano e inocuo; se puede revocar en GitHub.
