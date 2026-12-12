## Purpose

Muestra en el Resumen el perfil público y el calendario de contribuciones de la cuenta de GitHub configurada, junto al gasto en IA, y permite configurar esa cuenta en Ajustes.

## ADDED Requirements

### Requirement: Cuenta de GitHub en ajustes
Ajustes SHALL permitir guardar un usuario de GitHub válido (1–39 caracteres alfanuméricos o guiones, sin guion al inicio, al final ni dos seguidos) y un token personal opcional, mostrar «Conectado como @{usuario}» con «Desconectar», que borra usuario y token. Usuario vacío SHALL guardarse como sin cuenta. Un usuario no válido SHALL rechazarse con «Usuario de GitHub no válido».

#### Scenario: Usuario inválido
- **WHEN** se guarda el usuario `-octo`
- **THEN** se muestra «Usuario de GitHub no válido» y no se guarda

#### Scenario: Desconectar
- **WHEN** se pulsa «Desconectar»
- **THEN** el usuario y el token quedan vacíos y el Resumen muestra «Conecta GitHub»

### Requirement: Token protegido
El token SHALL guardarse solo en `settings.json` de este equipo, mostrarse enmascarado en Ajustes y MUST NOT aparecer en los registros de la app ni en la representación de depuración de los ajustes.

#### Scenario: Depuración
- **WHEN** se registran los ajustes con un token guardado
- **THEN** el registro muestra `***` en lugar del token

### Requirement: Contrato del perfil de GitHub
La app SHALL ofrecer a la interfaz el perfil de la cuenta configurada (usuario, nombre, bio, repos públicos, seguidores, contribuciones por día del último año, total del año, racha actual y máxima, si es aproximado, fecha de sincronización y si viene de caché antigua), nada si no hay cuenta, y los errores `offline`, `not_found`, `unauthorized` o `rate_limited`.

#### Scenario: Sin cuenta
- **WHEN** no hay usuario de GitHub guardado
- **THEN** la petición del perfil no devuelve nada

### Requirement: Perfil vacío mientras no hay conexión con GitHub
Mientras la descarga del perfil no esté disponible, la petición del perfil SHALL no devolver nada aunque haya usuario guardado.

#### Scenario: Usuario guardado
- **WHEN** hay usuario guardado y se pide el perfil
- **THEN** no se devuelve nada y no se hace ninguna petición de red

### Requirement: Panel de GitHub en el Resumen
El Resumen SHALL mostrar un panel con un identicon generado localmente a partir del usuario, nombre, usuario, bio, repos públicos, seguidores, contribuciones del último año, rachas actual y máxima y «Sincronizado hace {tiempo}». Desde 1280 px de ancho SHALL ocupar una columna derecha fija de 400 px; por debajo, una banda compacta encima del contenido.

#### Scenario: Ventana ancha
- **WHEN** la ventana mide 1440 px
- **THEN** el panel ocupa la columna derecha de 400 px y se queda fijo al desplazar

#### Scenario: Ventana estrecha
- **WHEN** la ventana mide 1200 px
- **THEN** el panel aparece encima del contenido a todo el ancho

### Requirement: Calendario de contribuciones
El panel SHALL mostrar por defecto las últimas 26 semanas (de lunes a domingo, con la semana actual en la última columna) y, con «Año», 53 semanas en un panel superpuesto que se cierra con ×, «6 meses» o Escape. Los niveles SHALL ser: 0 contribuciones → 0; 1–3 → 1; 4–6 → 2; 7–10 → 3; 11 o más → 4. Cada día SHALL ser navegable y anunciar «{n} contribuciones el {fecha}».

#### Scenario: Nivel
- **WHEN** un día tiene 7 contribuciones
- **THEN** su celda tiene nivel 3

#### Scenario: Detalle de un día
- **WHEN** el foco está en el 3 dic 2026 con 12 contribuciones
- **THEN** el pie del calendario dice «12 contribuciones el 3 dic 2026»

### Requirement: Estados del panel de GitHub
Sin cuenta o sin perfil, el panel SHALL mostrar «Conecta GitHub» con «Conectar GitHub», que abre la cuenta de GitHub en Ajustes. Cargando, esqueletos. Con caché antigua, «Sin conexión · actualizado hace {tiempo}». Con error: `offline` «Sin conexión con GitHub» y «Reintentar»; `not_found` «No existe el usuario @{usuario} en GitHub»; `unauthorized` «El token de GitHub no es válido»; `rate_limited` «GitHub ha limitado las peticiones. Vuelve a intentarlo más tarde.».

#### Scenario: Sin perfil
- **WHEN** hay usuario guardado pero no llega perfil
- **THEN** el panel muestra «Conecta GitHub»

#### Scenario: Usuario inexistente
- **WHEN** la petición falla con `not_found` para `octocatx`
- **THEN** el panel muestra «No existe el usuario @octocatx en GitHub»
