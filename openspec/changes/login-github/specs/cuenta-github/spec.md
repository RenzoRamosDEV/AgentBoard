## Purpose

Conecta la cuenta de GitHub del usuario mediante OAuth Device Flow, guarda el token en el almacén de credenciales del sistema y conserva en los ajustes solo la identidad no secreta (login y emails verificados) que usan el panel de GitHub y la sección Git.

## ADDED Requirements

### Requirement: Solicitud del código de dispositivo
Al pulsar «Conectar con GitHub», la app SHALL pedir un código con `POST https://github.com/login/device/code` enviando el `client_id` público de la app y `scope = "read:user user:email"`, y aceptando JSON. La interfaz SHALL recibir el `user_code`, la `verification_uri` y la fecha de caducidad (ahora + `expires_in`); el `device_code` MUST NOT llegar a la interfaz. Ninguna petición MUST llevar secreto de cliente.

#### Scenario: Código recibido
- **GIVEN** GitHub responde 200 con `device_code = "d1"`, `user_code = "WDJB-MJHT"`, `verification_uri = "https://github.com/login/device"`, `expires_in = 900` e `interval = 5`, y ahora es `T`
- **WHEN** se pulsa «Conectar con GitHub»
- **THEN** la interfaz recibe `WDJB-MJHT`, `https://github.com/login/device` y caducidad `T + 900 000` ms, y no recibe `d1`

#### Scenario: Sin red al pedir el código
- **GIVEN** la petición del código falla por red o 5xx
- **WHEN** se pulsa «Conectar con GitHub»
- **THEN** el inicio de sesión termina con el error `offline`

#### Scenario: URL de verificación inesperada
- **GIVEN** GitHub responde con `verification_uri = "https://evil.test/device"`
- **WHEN** se pide el código
- **THEN** el inicio de sesión termina con el error `unexpected` y no se muestra ninguna URL

### Requirement: Sondeo del token respetando el intervalo
Tras recibir el código, la app SHALL sondear `POST https://github.com/login/oauth/access_token` con el `client_id`, el `device_code` y `grant_type = "urn:ietf:params:oauth:grant-type:device_code"`, esperando `interval` segundos antes de cada intento. `authorization_pending` SHALL continuar el sondeo; `slow_down` SHALL sumar 5 s al intervalo para todos los intentos siguientes.

#### Scenario: Pendiente y después autorizado
- **GIVEN** `interval = 5` y GitHub responde `authorization_pending` y después un `access_token`
- **WHEN** se sondea con un reloj simulado que empieza en `T`
- **THEN** se hacen dos peticiones, en `T + 5 s` y `T + 10 s`, y el inicio de sesión continúa con el token

#### Scenario: Más despacio
- **GIVEN** `interval = 5` y GitHub responde `slow_down`, después `authorization_pending` y después un `access_token`
- **WHEN** se sondea desde `T`
- **THEN** las peticiones se hacen en `T + 5 s`, `T + 15 s` y `T + 25 s`

### Requirement: Fin del sondeo sin token
El sondeo SHALL terminar con `expired` ante `expired_token` o al alcanzar la caducidad sin token; con `denied` ante `access_denied`; con `offline` tras 3 fallos de red o 5xx consecutivos (un fallo aislado se reintenta en el siguiente intervalo); y con `unexpected` ante cualquier otro error o respuesta ilegible. Tras terminar no SHALL hacerse ninguna petición más.

#### Scenario: Usuario deniega
- **GIVEN** GitHub responde `access_denied`
- **WHEN** se sondea
- **THEN** el inicio de sesión termina con `denied` y no hay más peticiones

#### Scenario: Caducidad alcanzada
- **GIVEN** `expires_in = 10`, `interval = 5` y GitHub responde siempre `authorization_pending`
- **WHEN** se sondea desde `T`
- **THEN** se sondea solo en `T + 5 s` (no se sondea en la caducidad ni después) y el inicio de sesión termina con `expired` en `T + 10 s`

#### Scenario: Fallos de red
- **GIVEN** el sondeo falla por red, después responde `authorization_pending`, después falla 3 veces seguidas por red
- **WHEN** se sondea
- **THEN** el inicio de sesión termina con `offline` tras la quinta petición

### Requirement: Cancelación del inicio de sesión
El usuario SHALL poder cancelar mientras se espera la autorización. Cancelar SHALL detener la espera sin esperar al intervalo pendiente, terminar con `cancelled` y no hacer más peticiones. Iniciar un nuevo inicio de sesión SHALL cancelar el anterior; solo SHALL haber uno activo.

#### Scenario: Cancelar durante la espera
- **GIVEN** un sondeo esperando su siguiente intervalo
- **WHEN** se pulsa «Cancelar»
- **THEN** el inicio de sesión termina con `cancelled` sin ninguna petición más y no se guarda nada

#### Scenario: Segundo inicio
- **GIVEN** un inicio de sesión esperando autorización
- **WHEN** se pulsa otra vez «Conectar con GitHub»
- **THEN** el primero termina con `cancelled` y solo el segundo sigue sondeando

### Requirement: Identidad de la cuenta conectada
Con el token, la app SHALL leer `GET https://api.github.com/user` (login, id) y `GET https://api.github.com/user/emails`. `githubUser` SHALL ser el login y `githubEmails` los emails con `verified = true` en minúsculas, más `{id}+{login}@users.noreply.github.com` en minúsculas, sin duplicados y ordenados. Si `/user/emails` responde 403 o 404, SHALL usarse el `email` público de `/user` si lo hay más el noreply.

#### Scenario: Emails verificados
- **GIVEN** `/user` devuelve `login = "Octocat"`, `id = 583231` y `/user/emails` devuelve `Octo@X.com` verificado y `otro@x.com` no verificado
- **WHEN** termina la autorización
- **THEN** `githubUser = "Octocat"` y `githubEmails = ["583231+octocat@users.noreply.github.com", "octo@x.com"]`

#### Scenario: Sin permiso para los emails
- **GIVEN** `/user` devuelve `email = "pub@x.com"` y `/user/emails` responde 404
- **WHEN** se completa la identidad
- **THEN** `githubEmails` contiene `pub@x.com` y el noreply

#### Scenario: Fallo al leer la identidad
- **GIVEN** `/user` responde 401 o falla por red tras recibir el token
- **WHEN** termina la autorización
- **THEN** el inicio de sesión termina con `unauthorized` u `offline`, el token no se guarda y los ajustes no cambian

### Requirement: Token en el almacén de credenciales del sistema
El token SHALL guardarse solo en el almacén de credenciales del sistema operativo (Administrador de credenciales de Windows, Llavero de macOS, Secret Service en Linux), bajo una entrada propia de AgentBoard. La cuenta SHALL quedar conectada solo después de guardar el token y la identidad. Una cuenta conectada SHALL ser la que tiene `githubUser` y un token en el almacén.

#### Scenario: Conexión completa
- **GIVEN** autorización e identidad correctas con token `gho_x`
- **WHEN** termina el inicio de sesión
- **THEN** el almacén tiene `gho_x`, `settings.json` tiene `githubUser` y `githubEmails` y no contiene `gho_x`

### Requirement: Sin almacén no hay conexión
Si el almacén de credenciales no está disponible o falla al guardar, el inicio de sesión SHALL terminar con el error `keychain`, mostrar «No se pudo acceder al almacén de credenciales del sistema» y dejar la cuenta desconectada. La app MUST NOT guardar el token en ningún otro sitio.

#### Scenario: Almacén no disponible
- **GIVEN** el almacén devuelve error al guardar
- **WHEN** termina la autorización
- **THEN** el inicio de sesión termina con `keychain`, ningún archivo contiene el token y `githubUser` no cambia

### Requirement: Secreto fuera de archivos, registros e interfaz
El token y el `device_code` MUST NOT aparecer en `settings.json`, `github-cache.json`, los registros de la app en ningún nivel, los mensajes de error ni las respuestas a la interfaz. El token SHALL enviarse solo a `https://api.github.com/`; las peticiones a `https://github.com/login/` MUST NOT llevar `Authorization`.

#### Scenario: Registros al nivel más detallado
- **GIVEN** registros al nivel más detallado y token `gho_x`
- **WHEN** se completa o falla un inicio de sesión y se pide el perfil
- **THEN** ni los registros, ni los archivos de la app, ni lo devuelto a la interfaz contienen `gho_x`

### Requirement: Estado de la cuenta
La app SHALL ofrecer a la interfaz el estado de la cuenta: conectada con login y emails, o desconectada. Con `githubUser` y sin token en el almacén SHALL considerarse desconectada. Con token pero sin `githubEmails`, la app SHALL completar la identidad con el token antes de responder; si falla, SHALL responder conectada con los emails vacíos.

#### Scenario: Usuario sin token
- **GIVEN** `githubUser = "octocat"` y el almacén sin token
- **WHEN** se pide el estado de la cuenta
- **THEN** la cuenta está desconectada

#### Scenario: Token migrado sin emails
- **GIVEN** token en el almacén, `githubUser` vacío y `githubEmails` vacío
- **WHEN** se pide el estado de la cuenta y `/user` y `/user/emails` responden bien
- **THEN** se guardan `githubUser` y `githubEmails` y la cuenta está conectada

### Requirement: Migración del token en texto plano
Al arrancar, si `settings.json` contiene `githubToken`, la app SHALL moverlo al almacén y reescribir el archivo sin ese campo, conservando el resto de valores. Si el almacén falla, el campo SHALL eliminarse igualmente del archivo, la cuenta quedará desconectada y se registrará un aviso sin el token. Un `githubUser` antiguo sin token SHALL tratarse como cuenta desconectada.

#### Scenario: Token antiguo migrado
- **GIVEN** `settings.json` con `githubUser = "octocat"` y `githubToken = "ghp_x"`
- **WHEN** arranca la app
- **THEN** el almacén tiene `ghp_x`, `settings.json` ya no tiene `githubToken` y los demás valores no cambian

#### Scenario: Migración sin almacén
- **GIVEN** `settings.json` con `githubToken = "ghp_x"` y el almacén no disponible
- **WHEN** arranca la app
- **THEN** `settings.json` ya no contiene `ghp_x` y la cuenta está desconectada

### Requirement: Ajustes compatibles con versiones anteriores
Un `settings.json` sin `githubEmails` SHALL leerse con lista vacía; uno con `githubToken` SHALL leerse sin error. La app MUST NOT volver a escribir `githubToken`. Guardar los ajustes desde la interfaz MUST conservar `githubUser` y `githubEmails`, que solo cambian al conectar, completar la identidad o desconectar.

#### Scenario: Guardar otro ajuste
- **GIVEN** cuenta conectada como `octocat`
- **WHEN** la interfaz guarda un cambio de acento con `githubUser = null`
- **THEN** `githubUser` sigue siendo `octocat` y `githubEmails` no cambia

### Requirement: Desconexión
«Desconectar» SHALL borrar el token del almacén, vaciar `githubUser` y `githubEmails`, borrar `github-cache.json` y la caché en memoria del perfil, y mostrar el enlace «Revocar el acceso en GitHub» a `https://github.com/settings/connections/applications/{client_id}`. Si el token no puede borrarse, SHALL mostrarse el error `keychain` y los ajustes no SHALL cambiar.

#### Scenario: Desconectar
- **GIVEN** cuenta conectada con caché del perfil en disco
- **WHEN** se pulsa «Desconectar»
- **THEN** el almacén no tiene token, `githubUser` y `githubEmails` están vacíos, `github-cache.json` no existe y se muestra el enlace de revocación

#### Scenario: Almacén falla al desconectar
- **GIVEN** el almacén devuelve error al borrar
- **WHEN** se pulsa «Desconectar»
- **THEN** se muestra «No se pudo acceder al almacén de credenciales del sistema» y la cuenta sigue conectada

### Requirement: Cuenta de GitHub en Ajustes desconectada
Sin cuenta conectada, la sección Cuenta de GitHub de Ajustes SHALL mostrar una explicación breve y el botón «Conectar con GitHub», sin campos para escribir usuario ni token.

#### Scenario: Sin campos manuales
- **GIVEN** cuenta desconectada
- **WHEN** se abre Ajustes → Cuenta de GitHub
- **THEN** se ve «Conectar con GitHub» y no hay campos de usuario ni de token

### Requirement: Cuenta de GitHub en Ajustes esperando autorización
Mientras se espera, la sección SHALL mostrar el `user_code` en grande, «Copiar» (copia el código), «Abrir GitHub» (abre la URL de verificación en el navegador del sistema), una cuenta atrás en minutos y segundos hasta la caducidad y «Cancelar». Solo SHALL abrirse `https://github.com/login/device` y la URL de revocación de la app.

#### Scenario: Copiar el código
- **GIVEN** el código `WDJB-MJHT` en espera
- **WHEN** se pulsa «Copiar»
- **THEN** el portapapeles contiene `WDJB-MJHT` y el botón indica «Copiado»

#### Scenario: Cuenta atrás
- **GIVEN** caducidad dentro de 900 s
- **WHEN** pasan 61 s
- **THEN** la cuenta atrás muestra `13:59`

### Requirement: Cuenta de GitHub en Ajustes conectada
Con cuenta conectada, la sección SHALL mostrar el avatar (o el identicon si no hay), el nombre, `@login` y «Desconectar», reutilizando el perfil del panel de GitHub.

#### Scenario: Conectada
- **GIVEN** cuenta conectada como `octocat` con nombre «The Octocat»
- **WHEN** se abre Ajustes → Cuenta de GitHub
- **THEN** se ven el avatar, «The Octocat», «@octocat» y «Desconectar»

### Requirement: Cuenta de GitHub en Ajustes con error
Si el inicio de sesión termina con error, la sección SHALL mostrar: `expired` «El código ha caducado»; `denied` «Has denegado el acceso en GitHub»; `offline` «Sin conexión con GitHub»; `keychain` «No se pudo acceder al almacén de credenciales del sistema»; otro, «No se pudo conectar con GitHub»; siempre con «Reintentar», que inicia un nuevo inicio de sesión. `cancelled` SHALL volver al estado desconectado sin mensaje.

#### Scenario: Código caducado
- **GIVEN** el inicio de sesión termina con `expired`
- **WHEN** se muestra la sección
- **THEN** aparece «El código ha caducado» con «Reintentar»

#### Scenario: Cancelado
- **GIVEN** el inicio de sesión termina con `cancelled`
- **WHEN** se muestra la sección
- **THEN** aparece el estado desconectado con «Conectar con GitHub»

### Requirement: Textos de la cuenta traducidos
Todos los textos nuevos de la cuenta de GitHub SHALL estar en español, inglés, portugués y francés.

#### Scenario: Interfaz en inglés
- **GIVEN** el idioma es English
- **WHEN** se muestra el estado desconectado
- **THEN** el botón dice «Connect with GitHub»
