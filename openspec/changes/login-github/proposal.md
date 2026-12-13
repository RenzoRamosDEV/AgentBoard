# Proposal

## Why

Hoy la cuenta de GitHub se configura escribiendo un usuario libre y, opcionalmente, un token que se guarda en texto plano en `settings.json`. Nada garantiza que el usuario escrito sea de quien usa la app, el token queda expuesto en disco y la sección Git no puede saber qué commits son realmente del usuario. Conectar la cuenta de verdad (OAuth Device Flow) da una identidad verificada, emails verificados para filtrar commits propios y un token guardado en el almacén seguro del sistema.

## What Changes

- **BREAKING (UI de Ajustes)**: se eliminan los campos manuales «Usuario de GitHub» y «Token personal». La sección Cuenta de GitHub pasa a tener cuatro estados: desconectado («Conectar con GitHub»), esperando (código de usuario grande, «Copiar», «Abrir GitHub», cuenta atrás hasta la caducidad, «Cancelar»), conectado (avatar, nombre, @login, «Desconectar») y error (caducado, denegado, sin red → «Reintentar»).
- Inicio de sesión con OAuth Device Flow contra una OAuth App propia (`client_id` público compilado en la app, sin secreto de cliente, tokens sin caducidad ni refresh token), scopes `read:user user:email`, sondeo que respeta `interval` y `slow_down`, cancelable.
- Tras autorizar, la app lee `GET /user` y `GET /user/emails`; `settings.json` guarda solo datos no secretos: `githubUser` (login) y `githubEmails` (emails verificados + `{id}+{login}@users.noreply.github.com`).
- El token se guarda en el almacén de credenciales del sistema (Windows Credential Manager, macOS Keychain, Linux Secret Service); nunca en `settings.json`, registros, caché ni interfaz. Sin almacén disponible se muestra un error y no hay alternativa en texto plano.
- Migración: un `githubToken` en texto plano de un `settings.json` antiguo se mueve al almacén y se elimina del archivo; el archivo sigue siendo legible por versiones anteriores.
- Desconectar borra el token del almacén, `githubUser`, `githubEmails` y la caché de GitHub (`github-cache.json` y memoria), y muestra el enlace para revocar la app en GitHub.
- Panel de GitHub del Resumen: siempre autenticado (`GET /user` y GraphQL `viewer.contributionsCollection`, que incluye contribuciones privadas si el usuario lo permite en GitHub). **BREAKING**: desaparece el modo anónimo (perfil por `/users/{usuario}` y calendario por la página HTML pública).
- Sección Git y herramienta MCP `get_git_overview`: solo cuentan commits cuyo email de autor está en `githubEmails` (sin distinguir mayúsculas); las ramas sin commits propios en el periodo se ocultan. El MCP lee los emails de `settings.json` y nunca el token.
- Documentación (README y wiki): qué hosts se contactan al conectar GitHub y que el token vive en el almacén de credenciales del sistema.

## Capabilities

### New Capabilities
- `cuenta-github`: conexión de la cuenta de GitHub por Device Flow, almacenamiento seguro del token, identidad y emails verificados, migración del token antiguo, desconexión y su interfaz en Ajustes.

### Modified Capabilities
- `perfil-github`: el perfil y el calendario se piden siempre con la cuenta conectada (`/user`, `viewer`); se eliminan el usuario escrito a mano, el token en ajustes y el calendario anónimo; cambian los estados del panel sin conexión o con token revocado.
- `coste-git`: los commits propios se identifican por `githubEmails` en lugar de `user.email` de cada repo; la tabla de ramas oculta ramas sin commits propios; la pantalla Git y `get_git_overview` exigen una cuenta conectada.

## Impact

- Backend Rust (`src-tauri/src/`): nuevo submódulo de inicio de sesión y almacén de secretos en `github/`; `settings.rs` (campo `githubEmails`, migración y lectura compatible de `githubToken`); `commands.rs` y `lib.rs` (comandos nuevos, estado del inicio de sesión, plugin opener); `git.rs`/`git/repo.rs` (filtro por emails); `github/` deja de usar `parse.rs` HTML y la validación de usuario en URL.
- Servidor MCP (`src-tauri/mcp/`): `get_git_overview` recibe los emails de `settings.json`.
- Frontend (`src/`): `lib/api.ts` y `dev/mock.ts` (tipos y comandos), `screens/settings/Settings.tsx` (sección GitHub nueva), `screens/overview` (panel sin conexión), `screens/git/Git.tsx` (condición de cuenta conectada), `lib/i18n.ts` (es/en/pt/fr).
- Dependencias nuevas en `src-tauri/Cargo.toml`: `keyring` (almacén del sistema) y `tauri-plugin-opener` (abrir la URL de verificación en el navegador del sistema); ninguna en `package.json`.
- Red: nuevos destinos `https://github.com/login/device/code` y `https://github.com/login/oauth/access_token`; desaparece `https://github.com/users/{usuario}/contributions`.
- Documentación: README (Peticiones de red, privacidad) y `docs/wiki/`.
