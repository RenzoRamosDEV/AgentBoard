## REMOVED Requirements

### Requirement: Perfil vacío mientras no hay conexión con GitHub
**Reason**: La descarga real del perfil y del calendario sustituye a la respuesta vacía provisional.
**Migration**: Ninguna; el contrato del perfil no cambia y la interfaz ya maneja perfil, caché antigua y errores.

## ADDED Requirements

### Requirement: Peticiones solo con usuario configurado
La petición del perfil SHALL devolver nada sin hacer ninguna petición de red ni leer la caché cuando no hay usuario de GitHub guardado. Las peticiones a GitHub MUST hacerse solo cuando la interfaz pide el perfil; no SHALL haber refresco en segundo plano ni periódico.

#### Scenario: Sin usuario configurado
- **GIVEN** no hay usuario de GitHub guardado
- **WHEN** se pide el perfil con `force = false`
- **THEN** no se devuelve nada y no se hace ninguna petición de red

### Requirement: Validación del usuario antes de construir URLs
El usuario MUST validarse con la expresión `^[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}$` (el mismo criterio que Ajustes) antes de insertarlo en cualquier URL. Un usuario no válido SHALL rechazarse con el mensaje «usuario de GitHub no válido» sin ninguna petición.

#### Scenario: Usuario con barra
- **GIVEN** el usuario guardado es `octo/../x`
- **WHEN** se pide el perfil
- **THEN** la petición falla con «usuario de GitHub no válido» y no se hace ninguna petición de red

### Requirement: Datos del perfil público
El perfil SHALL obtenerse de `GET https://api.github.com/users/{usuario}`: `login`, `name`, `bio`, `public_repos` como repos públicos y `followers` como seguidores. Una respuesta 404 SHALL producir `not_found`; 401, `unauthorized`; 429, o 403 con un cuerpo que contiene «rate limit», `rate_limited`; un 5xx SHALL tratarse como fallo de red; cualquier otro estado distinto de 200, el mensaje «GitHub respondió {estado}».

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

### Requirement: Avatar del perfil
El perfil SHALL incluir `avatarDataUrl`: la imagen de `avatar_url` de la respuesta REST, pedida con `s=96`, como `data:<tipo>;base64,<datos>`. La URL MUST empezar por `https://avatars.githubusercontent.com/` y la petición MUST NOT llevar `Authorization`.

#### Scenario: Avatar descargado
- **GIVEN** token `ghp_x`, `avatar_url = "https://avatars.githubusercontent.com/u/583231?v=4"` y esa URL con `&s=96` responde 200 `image/png` con los bytes `foo`
- **WHEN** se pide el perfil
- **THEN** `avatarDataUrl = "data:image/png;base64,Zm9v"` y la petición del avatar no lleva `Authorization`

#### Scenario: Avatar de otro host
- **GIVEN** `avatar_url = "https://evil.test/a.png"`
- **WHEN** se pide el perfil
- **THEN** no se pide esa URL y el perfil se devuelve con `avatarDataUrl = null`

### Requirement: Avatar opcional y limitado
Solo SHALL aceptarse una respuesta 200 de tipo `image/png`, `image/jpeg`, `image/gif` o `image/webp` de como máximo 262 144 bytes; cualquier otro caso SHALL dejar `avatarDataUrl = null` sin que falle el perfil. El avatar SHALL guardarse en la caché con el resto del perfil.

#### Scenario: Avatar demasiado grande o de tipo no admitido
- **GIVEN** el avatar responde 200 con 262 145 bytes, o con `text/html`, o la descarga falla
- **WHEN** se pide el perfil
- **THEN** el perfil se devuelve con `avatarDataUrl = null`

### Requirement: Avatar en la interfaz
El panel SHALL mostrar la imagen redonda con el login como texto alternativo y, si `avatarDataUrl` es `null`, el identicon local.

#### Scenario: Avatar en la interfaz
- **GIVEN** un perfil con `avatarDataUrl` de tipo `data:image/png`
- **WHEN** se muestra el panel
- **THEN** se dibuja una imagen con ese origen y el login como texto alternativo

#### Scenario: Sin avatar en la interfaz
- **GIVEN** un perfil con `avatarDataUrl = null`
- **WHEN** se muestra el panel
- **THEN** se dibuja el identicon del login en lugar de la imagen

### Requirement: Calendario con token
Con token configurado, el calendario SHALL obtenerse con `POST https://api.github.com/graphql`, consultando `contributionsCollection.contributionCalendar.weeks.contributionDays { date contributionCount }` del usuario (variable `login`); los días SHALL ser todos los `contributionDays` y `approximate = false`. Con token no SHALL pedirse la página pública de contribuciones.

#### Scenario: Calendario exacto
- **GIVEN** token `ghp_x` y GraphQL devuelve los días `2026-12-03` con 12 y `2026-12-04` con 0
- **WHEN** se pide el perfil
- **THEN** `days = [{2026-12-03, 12}, {2026-12-04, 0}]`, `approximate = false` y no se pide `https://github.com/users/octocat/contributions`

### Requirement: Errores del calendario con token
Un error GraphQL de tipo `NOT_FOUND` SHALL producir `not_found`; de tipo `RATE_LIMITED`, `rate_limited`; cualquier otro, el mensaje «GitHub respondió con errores». HTTP 401 SHALL producir `unauthorized` y los demás estados se tratan como en el perfil.

#### Scenario: Token rechazado
- **GIVEN** GraphQL responde 401
- **WHEN** se pide el perfil
- **THEN** la petición falla con `unauthorized` sin usar la caché

#### Scenario: Usuario inexistente en GraphQL
- **GIVEN** GraphQL responde 200 con `errors = [{ "type": "NOT_FOUND" }]`
- **WHEN** se pide el perfil
- **THEN** la petición falla con `not_found`

### Requirement: Calendario sin token
Sin token, el calendario SHALL obtenerse de `GET https://github.com/users/{usuario}/contributions` (HTML). Cada celda `<td` con clase `ContributionCalendar-day` aporta su `data-date` (AAAA-MM-DD) y su `id`; el recuento SHALL salir del texto del `<tool-tip for="{id}">`: «No contributions…» es 0 y un texto que empieza por un entero (con comas de miles) es ese entero. Una respuesta 404 SHALL producir `not_found`.

#### Scenario: Recuentos de los tooltips
- **GIVEN** el HTML contiene la celda `data-date="2026-12-03" id="contribution-day-component-3-48" data-level="3"` con tooltip «12 contributions on December 3rd.» y la celda `data-date="2026-12-04" id="contribution-day-component-4-48" data-level="0"` con tooltip «No contributions on December 4th.»
- **WHEN** se pide el perfil sin token
- **THEN** `days = [{2026-12-03, 12}, {2026-12-04, 0}]` y `approximate = false`

#### Scenario: Miles con coma
- **GIVEN** un tooltip dice «1,234 contributions on March 1st.»
- **WHEN** se lee el calendario
- **THEN** ese día cuenta 1234

### Requirement: Calendario aproximado
Si algún día del HTML no tiene un tooltip legible, todos los recuentos de esa respuesta SHALL tomarse de `data-level` con la tabla 0→0, 1→1, 2→4, 3→7, 4→11 y `approximate = true`. Un HTML sin ningún día legible SHALL rechazarse con «no se pudo leer el calendario de GitHub».

#### Scenario: Falta un tooltip
- **GIVEN** dos celdas con `data-level` 3 y 0 y solo la primera tiene tooltip
- **WHEN** se lee el calendario
- **THEN** los recuentos son 7 y 0 y `approximate = true`

#### Scenario: HTML ilegible
- **GIVEN** la página responde 200 con un HTML sin celdas de contribuciones
- **WHEN** se pide el perfil sin token
- **THEN** la petición falla con «no se pudo leer el calendario de GitHub»

### Requirement: Normalización del calendario
`days` SHALL quedar ordenado por fecha ascendente, sin fechas duplicadas y recortado a los últimos 371 días que terminan en la fecha más reciente devuelta por GitHub. `totalLastYear` SHALL ser la suma de los recuentos de los últimos 365 días de `days`.

#### Scenario: Recorte
- **GIVEN** GitHub devuelve 380 días consecutivos con 1 contribución cada uno
- **WHEN** se pide el perfil
- **THEN** `days` tiene 371 días que terminan en la fecha más reciente y `totalLastYear = 365`

#### Scenario: Desordenado y duplicado
- **GIVEN** GitHub devuelve `2026-12-04`, `2026-12-03`, `2026-12-04`
- **WHEN** se pide el perfil
- **THEN** `days` contiene `2026-12-03` y `2026-12-04` una sola vez cada uno, en ese orden

### Requirement: Rachas calculadas en local
`currentStreak` SHALL ser el número de días consecutivos con recuento > 0 que terminan en el último día de `days`; si ese día tiene 0, la racha termina en el día anterior; si ambos tienen 0, es 0. `longestStreak` SHALL ser la mayor racha de días consecutivos con recuento > 0 dentro de `days`. Un hueco de fechas MUST cortar la racha.

#### Scenario: Racha que termina hoy
- **GIVEN** los últimos días tienen 3, 0, 2, 5, 1
- **WHEN** se calculan las rachas
- **THEN** `currentStreak = 3` y `longestStreak = 3`

#### Scenario: Hoy aún sin contribuciones
- **GIVEN** los últimos días tienen 2, 4, 1, 0
- **WHEN** se calculan las rachas
- **THEN** `currentStreak = 3` y `longestStreak = 3`

#### Scenario: Dos días sin contribuciones
- **GIVEN** los días tienen 1, 0, 0
- **WHEN** se calculan las rachas
- **THEN** `currentStreak = 0` y `longestStreak = 1`

#### Scenario: Sin contribuciones
- **GIVEN** los días tienen 0, 0, 0
- **WHEN** se calculan las rachas
- **THEN** `currentStreak = 0` y `longestStreak = 0`

### Requirement: Caché del perfil durante una hora
Tras una descarga correcta de perfil y calendario, el perfil SHALL guardarse con `fetchedAt` = ahora en `github-cache.json`, en la misma carpeta que `pricing-cache.json`, con escritura atómica. Si existe caché del mismo usuario (sin distinguir mayúsculas) con menos de 3 600 000 ms y `force = false`, SHALL devolverse sin red con `stale = false`. Una caché de otro usuario MUST ignorarse.

#### Scenario: Caché fresca
- **GIVEN** caché de `octocat` con `fetchedAt = ahora − 3 599 999`
- **WHEN** se pide el perfil de `octocat` con `force = false`
- **THEN** se devuelve la caché con `stale = false` sin peticiones de red

#### Scenario: Caché caducada
- **GIVEN** caché de `octocat` con `fetchedAt = ahora − 3 600 000`
- **WHEN** se pide el perfil con `force = false`
- **THEN** se descarga de nuevo y la caché queda con `fetchedAt = ahora`

#### Scenario: Forzar
- **GIVEN** caché fresca de `octocat`
- **WHEN** se pide el perfil con `force = true`
- **THEN** se descarga de nuevo

#### Scenario: Otro usuario
- **GIVEN** caché fresca de `hubot` y el usuario guardado es `octocat`
- **WHEN** se pide el perfil
- **THEN** se descarga el de `octocat` y sustituye a la caché de `hubot`

### Requirement: Caché antigua sin conexión
Si la descarga falla por fallo de red, 5xx o `rate_limited` y hay caché del mismo usuario de cualquier antigüedad, SHALL devolverse esa caché con `stale = true` y su `fetchedAt` original. Sin caché utilizable, el fallo de red o 5xx SHALL producir `offline` y el límite `rate_limited`. `not_found` y `unauthorized` MUST NOT usar la caché.

#### Scenario: Sin red con caché antigua
- **GIVEN** caché de `octocat` con `fetchedAt = ahora − 2 h` y la red falla
- **WHEN** se pide el perfil con `force = false`
- **THEN** se devuelve la caché con `stale = true` y `fetchedAt` sin cambios

#### Scenario: Sin red y sin caché
- **GIVEN** no hay caché y la red falla
- **WHEN** se pide el perfil
- **THEN** la petición falla con `offline`

#### Scenario: Usuario inexistente con caché
- **GIVEN** la API responde 404 al perfil y hay caché antigua del mismo usuario
- **WHEN** se pide el perfil
- **THEN** la petición falla con `not_found` sin usar la caché

### Requirement: Caché de GitHub en modo solo memoria
Con «Solo memoria» activa, la caché del perfil SHALL vivir solo en la memoria del proceso: `github-cache.json` MUST NOT leerse ni escribirse, y al activar la opción el archivo SHALL borrarse si existe.

#### Scenario: Activar solo memoria
- **GIVEN** existe `github-cache.json`
- **WHEN** el usuario activa «Solo memoria»
- **THEN** el archivo se borra y las siguientes descargas se cachean solo en memoria

### Requirement: Token solo hacia la API de GitHub
Todas las peticiones SHALL llevar `User-Agent: AgentBoard`; las de `api.github.com` además `Accept: application/vnd.github+json` y `X-GitHub-Api-Version: 2022-11-28`. `Authorization: Bearer {token}` MUST enviarse solo si hay token y solo a `https://api.github.com/`. Las redirecciones MUST NOT seguirse. Solo SHALL contactarse `api.github.com`, `github.com` y `avatars.githubusercontent.com`.

#### Scenario: Token solo a la API
- **GIVEN** token `ghp_x` y usuario `octocat`
- **WHEN** se descarga el perfil
- **THEN** las peticiones a `https://api.github.com/users/octocat` y a `https://api.github.com/graphql` llevan `Authorization: Bearer ghp_x` y no se pide `https://github.com/users/octocat/contributions`

#### Scenario: Sin token
- **GIVEN** usuario `octocat` sin token
- **WHEN** se descarga el perfil
- **THEN** ninguna petición lleva `Authorization` y las de `https://github.com/users/octocat/contributions` y del avatar llevan solo `User-Agent: AgentBoard`

### Requirement: Token fuera de logs, caché y errores
El token MUST NOT aparecer en los registros de la app (ni en ningún nivel), en `github-cache.json`, en la caché en memoria ni en los mensajes de error devueltos a la interfaz. Los registros MUST NOT incluir cabeceras ni ajustes.

#### Scenario: Descarga con token
- **GIVEN** token `ghp_x` y registros activos al nivel más detallado
- **WHEN** se descarga el perfil, correcta o fallidamente
- **THEN** ni los registros, ni `github-cache.json`, ni el error devuelto contienen `ghp_x`
