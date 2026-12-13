## MODIFIED Requirements

### Requirement: Commits del periodo
Los commits SHALL ser los commits sin merge de las ramas locales con fecha de commit dentro del periodo cuyo email de autor coincide, sin distinguir mayúsculas, con alguno de los `githubEmails` de la cuenta de GitHub conectada. El `user.email` de cada repo MUST NOT usarse para decidir qué commits son propios. Los commits SHALL deduplicarse por hash; `shortHash` SHALL ser los 7 primeros caracteres y `ts` la fecha de commit en epoch ms.

#### Scenario: Autor ajeno
- **GIVEN** `githubEmails = ["yo@x.com"]` y un commit de `otro@x.com` en el periodo
- **WHEN** se pide el resumen de Git
- **THEN** ese commit no cuenta

#### Scenario: Email con distinta capitalización
- **GIVEN** `githubEmails = ["yo@x.com"]` y un commit de `Yo@X.com`
- **WHEN** se pide el resumen de Git
- **THEN** el commit cuenta

#### Scenario: Email noreply de GitHub
- **GIVEN** `githubEmails = ["583231+octocat@users.noreply.github.com", "yo@x.com"]` y commits de ambos emails
- **WHEN** se pide el resumen de Git
- **THEN** cuentan los dos commits

#### Scenario: user.email del repo distinto
- **GIVEN** `githubEmails = ["yo@x.com"]`, un repo con `user.email = trabajo@empresa.com` y commits de `trabajo@empresa.com`
- **WHEN** se pide el resumen de Git
- **THEN** esos commits no cuentan

### Requirement: Tabla de ramas calculada
La tabla SHALL incluir solo las ramas locales no por defecto con al menos un commit propio del periodo atribuido; una rama con sesiones pero sin commits propios en el periodo SHALL ocultarse, y las ramas de sesiones que no existen como rama local SHALL excluirse. Orden: `costUsd` descendente, después `lastTs` descendente, después `branch` ascendente.

#### Scenario: Rama borrada
- **GIVEN** sesiones con llamadas en `feat/borrada`, que no existe como rama local
- **WHEN** se pide el resumen de Git
- **THEN** `feat/borrada` no aparece en la tabla

#### Scenario: Rama sin commits propios
- **GIVEN** la rama local `feat/ajena` con sesiones en el periodo y solo commits de `otro@x.com`
- **WHEN** se pide el resumen de Git con `githubEmails = ["yo@x.com"]`
- **THEN** `feat/ajena` no aparece en la tabla ni cuenta en los KPIs de ramas

### Requirement: Resumen de Git por MCP
El servidor MCP SHALL ofrecer la herramienta `get_git_overview` con el mismo filtro que el resto de herramientas, que devuelve el resumen de Git con la zona horaria del sistema y los commits propios según los `githubEmails` guardados en `settings.json`. El servidor MCP MUST NOT leer el token ni acceder al almacén de credenciales. Sin `githubEmails`, la herramienta SHALL responder con el error «Conecta tu cuenta de GitHub en AgentBoard para ver el resumen de Git» sin lanzar git.

#### Scenario: Herramienta listada
- **WHEN** un cliente MCP pide la lista de herramientas
- **THEN** aparece `get_git_overview` con su esquema de entrada

#### Scenario: Emails de los ajustes
- **GIVEN** `settings.json` con `githubEmails = ["yo@x.com"]` y commits de `yo@x.com` y `otro@x.com`
- **WHEN** se llama a `get_git_overview`
- **THEN** solo cuentan los commits de `yo@x.com`

#### Scenario: Sin cuenta conectada
- **GIVEN** `settings.json` sin `githubEmails`
- **WHEN** se llama a `get_git_overview`
- **THEN** la herramienta responde con «Conecta tu cuenta de GitHub en AgentBoard para ver el resumen de Git» y no se lanza git

### Requirement: Estados de la pantalla Git
Sin cuenta de GitHub conectada, Git SHALL mostrar solo «Conecta tu cuenta de GitHub» con su explicación e «Ir a Ajustes», sin pedir el resumen. Con cuenta: sin repos SHALL mostrarse «Ningún proyecto con repositorio git en este periodo» con su explicación y «Ampliar a 90 días» (oculto con 90 días o Todo); sin git instalado, «No se encontró git en este equipo»; con repos omitidos, un aviso discreto «{n} repositorios no se pudieron leer» con la lista en su tooltip.

#### Scenario: Ampliar periodo
- **WHEN** no hay repos con 30 días y se pulsa «Ampliar a 90 días»
- **THEN** el periodo pasa a 90 días

#### Scenario: Git no instalado
- **WHEN** el resumen indica que git no está disponible
- **THEN** se muestra «No se encontró git en este equipo»

#### Scenario: Sin cuenta conectada
- **GIVEN** la cuenta de GitHub está desconectada
- **WHEN** se abre Git
- **THEN** se muestra «Conecta tu cuenta de GitHub», no se pide el resumen de Git e «Ir a Ajustes» abre la cuenta de GitHub en Ajustes

## ADDED Requirements

### Requirement: Resumen de Git sin cuenta conectada
Si no hay `githubEmails`, el resumen de Git de la app SHALL devolverse sin lanzar git, con `gitAvailable = true`, `repos = 0`, recuentos a 0, costes medios nulos y listas vacías.

#### Scenario: Sin emails
- **GIVEN** `githubEmails` vacío
- **WHEN** se pide el resumen de Git
- **THEN** se recibe el resumen vacío con `repos = 0` y no se lanza ninguna invocación de git
