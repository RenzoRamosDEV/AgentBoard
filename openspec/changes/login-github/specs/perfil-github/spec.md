## MODIFIED Requirements

### Requirement: Peticiones solo con usuario configurado
La petición del perfil SHALL devolver nada sin hacer ninguna petición de red ni leer la caché cuando no hay cuenta de GitHub conectada (`githubUser` y token en el almacén de credenciales). Las peticiones a GitHub MUST hacerse solo cuando la interfaz pide el perfil o el estado de la cuenta, o durante el inicio de sesión; no SHALL haber refresco en segundo plano ni periódico.

#### Scenario: Sin usuario configurado
- **GIVEN** no hay cuenta de GitHub conectada
- **WHEN** se pide el perfil con `force = false`
- **THEN** no se devuelve nada y no se hace ninguna petición de red

#### Scenario: Usuario antiguo sin token
- **GIVEN** `githubUser = "octocat"` y ningún token en el almacén
- **WHEN** se pide el perfil
- **THEN** no se devuelve nada y no se hace ninguna petición de red

### Requirement: Datos del perfil público
El perfil SHALL obtenerse de `GET https://api.github.com/user` con el token de la cuenta conectada: `login`, `name`, `bio`, `public_repos` como repos públicos y `followers` como seguidores. Una respuesta 404 SHALL producir `not_found`; 401, `unauthorized`; 429, o 403 con un cuerpo que contiene «rate limit», `rate_limited`; un 5xx SHALL tratarse como fallo de red; cualquier otro estado distinto de 200, el mensaje «GitHub respondió {estado}».

#### Scenario: Perfil correcto
- **GIVEN** la API responde 200 con `login = "octocat"`, `name = null`, `bio = "hola"`, `public_repos = 8`, `followers = 3`
- **WHEN** se pide el perfil
- **THEN** el perfil devuelto tiene `login = "octocat"`, `name = null`, `bio = "hola"`, `publicRepos = 8` y `followers = 3`

#### Scenario: Límite de peticiones
- **GIVEN** la API responde 403 con el cuerpo `{"message":"API rate limit exceeded for 1.2.3.4."}` y no hay caché
- **WHEN** se pide el perfil
- **THEN** la petición falla con `rate_limited`

#### Scenario: Estado inesperado
- **GIVEN** la API responde 302
- **WHEN** se pide el perfil
- **THEN** la petición falla con «GitHub respondió 302» y no se sigue la redirección

#### Scenario: Sin usuario en la URL
- **GIVEN** cuenta conectada como `octocat`
- **WHEN** se pide el perfil
- **THEN** se pide `https://api.github.com/user` y ninguna URL contiene el login

### Requirement: Calendario con token
El calendario SHALL obtenerse siempre con `POST https://api.github.com/graphql`, consultando `viewer.contributionsCollection.contributionCalendar.weeks.contributionDays { date contributionCount }` de la cuenta conectada, de modo que incluya las contribuciones privadas cuando el usuario lo permite en GitHub; los días SHALL ser todos los `contributionDays` y `approximate = false`. No SHALL pedirse nunca la página pública de contribuciones.

#### Scenario: Calendario exacto
- **GIVEN** cuenta conectada y GraphQL devuelve los días `2026-12-03` con 12 y `2026-12-04` con 0
- **WHEN** se pide el perfil
- **THEN** `days = [{2026-12-03, 12}, {2026-12-04, 0}]`, `approximate = false` y no se pide ninguna URL de `https://github.com/users/`

#### Scenario: Contribuciones privadas
- **GIVEN** el usuario tiene activadas las contribuciones privadas en GitHub y GraphQL las incluye en `contributionCount`
- **WHEN** se pide el perfil
- **THEN** los recuentos de `days` son los devueltos por GraphQL sin recalcular

### Requirement: Token solo hacia la API de GitHub
Todas las peticiones SHALL llevar `User-Agent: AgentBoard`; las de `api.github.com` además `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28` y `Authorization: Bearer {token}`. `Authorization` MUST enviarse solo a `https://api.github.com/`. Las redirecciones MUST NOT seguirse. Solo SHALL contactarse `api.github.com`, `github.com/login/` y `avatars.githubusercontent.com`.

#### Scenario: Token solo a la API
- **GIVEN** cuenta conectada con token `gho_x`
- **WHEN** se descarga el perfil
- **THEN** las peticiones a `https://api.github.com/user` y a `https://api.github.com/graphql` llevan `Authorization: Bearer gho_x` y la del avatar lleva solo `User-Agent: AgentBoard`

### Requirement: Estados del panel de GitHub
Sin cuenta conectada, el panel SHALL mostrar «Conecta GitHub» con «Conectar GitHub», que abre la cuenta de GitHub en Ajustes. Cargando, esqueletos. Con caché antigua, «Sin conexión · actualizado hace {tiempo}». Con error: `offline` «Sin conexión con GitHub» y «Reintentar»; `not_found` «No existe el usuario @{usuario} en GitHub»; `unauthorized` «GitHub ha rechazado la conexión. Vuelve a conectar tu cuenta.» con «Ir a Ajustes»; `rate_limited` «GitHub ha limitado las peticiones. Vuelve a intentarlo más tarde.».

#### Scenario: Sin perfil
- **WHEN** no hay cuenta conectada
- **THEN** el panel muestra «Conecta GitHub»

#### Scenario: Usuario inexistente
- **WHEN** la petición falla con `not_found` para `octocatx`
- **THEN** el panel muestra «No existe el usuario @octocatx en GitHub»

#### Scenario: Token revocado
- **WHEN** la petición falla con `unauthorized`
- **THEN** el panel muestra «GitHub ha rechazado la conexión. Vuelve a conectar tu cuenta.» y «Ir a Ajustes» abre la cuenta de GitHub en Ajustes

## REMOVED Requirements

### Requirement: Cuenta de GitHub en ajustes
**Reason**: El usuario y el token ya no se escriben a mano; la cuenta se conecta por OAuth Device Flow.
**Migration**: Ver la capacidad `cuenta-github` (estados de la sección en Ajustes, conexión y desconexión). Un usuario antiguo sin token queda desconectado.

### Requirement: Token protegido
**Reason**: El token deja de guardarse en `settings.json`.
**Migration**: Ver «Token en el almacén de credenciales del sistema», «Secreto fuera de archivos, registros e interfaz» y «Migración del token en texto plano» en `cuenta-github`.

### Requirement: Validación del usuario antes de construir URLs
**Reason**: Ninguna URL contiene ya el login: el perfil se pide a `/user` y el calendario a `viewer`.
**Migration**: Ninguna; el login lo devuelve GitHub con el token.

### Requirement: Calendario sin token
**Reason**: Sin cuenta conectada no se pide el perfil; con cuenta siempre hay token y el calendario sale de GraphQL.
**Migration**: Conectar la cuenta en Ajustes.

### Requirement: Calendario aproximado
**Reason**: Solo existía para el calendario HTML sin token, que se elimina.
**Migration**: Ninguna; `approximate` se mantiene en el contrato y vale siempre `false`.
