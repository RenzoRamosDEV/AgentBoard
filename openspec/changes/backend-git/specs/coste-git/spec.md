## REMOVED Requirements

### Requirement: Resumen de Git vacío mientras no se leen repositorios
**Reason**: La lectura real de los repositorios sustituye al resumen vacío provisional.
**Migration**: Ninguna; el contrato del resumen no cambia y la interfaz ya maneja datos reales y estados vacíos.

## ADDED Requirements

### Requirement: Lectura de solo consulta de los repositorios locales
La app SHALL obtener los datos de git ejecutando el binario `git` instalado, solo con subcomandos de lectura (`rev-parse`, `symbolic-ref`, `for-each-ref`, `log`, `merge-base`, `name-rev`, `config`), pasando cada argumento por separado (nunca a través de una shell), sin pedir credenciales, sin abrir ventanas de consola, sin red y sin modificar los repositorios.

#### Scenario: Sin escritura ni red
- **WHEN** se calcula el resumen de Git
- **THEN** solo se lanzan subcomandos de la lista de lectura y ninguno accede a la red

### Requirement: Límite de tiempo por invocación de git
Cada invocación de git MUST terminar en 10 s como máximo; al vencer, el proceso SHALL terminarse.

#### Scenario: Invocación que vence el tiempo
- **WHEN** una invocación de git tarda más de 10 s
- **THEN** el proceso se termina y el repo se trata como omitido con motivo `timeout`

### Requirement: Rutas de repo y privacidad en logs
Las rutas de repo MUST salir de la base de datos y validarse como directorios existentes antes de lanzar git. Ningún dato de git MUST escribirse en logs por encima del nivel `debug`.

#### Scenario: Ruta inexistente
- **WHEN** el `repo_root` de un proyecto no es un directorio existente
- **THEN** no se lanza git sobre esa ruta y el proyecto se ignora en silencio

### Requirement: Repositorios considerados
Los repos SHALL ser los `repo_root` distintos de los proyectos con al menos una sesión que cumple el filtro (periodo, agentes, proyectos) y que git reconoce como árbol de trabajo. Un `repo_root` que no es repo git SHALL ignorarse en silencio. `repos` SHALL ser el número de repos leídos con éxito.

#### Scenario: Proyecto sin repo
- **GIVEN** dos proyectos con sesiones en el periodo y solo uno es repo git
- **WHEN** se pide el resumen de Git
- **THEN** `repos = 1`, `skipped` está vacío y las cifras solo incluyen el repo git

### Requirement: Git no instalado
Si git no está instalado, el resumen SHALL devolverse vacío con `gitAvailable = false` y no SHALL lanzarse ninguna invocación más.

#### Scenario: Git ausente
- **GIVEN** la primera invocación de git indica que el binario no existe
- **WHEN** se pide el resumen de Git
- **THEN** devuelve `gitAvailable = false`, `repos = 0`, listas vacías y no hace más invocaciones

### Requirement: Repos omitidos
Un repo cuya lectura vence el tiempo o falla en cualquier paso SHALL omitirse por completo y añadirse a `skipped` con `project` = nombre del proyecto y `reason` = `"timeout"` o el mensaje de error de git recortado a 200 caracteres. El resto de repos SHALL aparecer completo.

#### Scenario: Timeout en un repo
- **GIVEN** la lectura de commits del repo `ml-pipeline` vence el tiempo
- **WHEN** se pide el resumen de Git
- **THEN** `skipped = [{ project: "ml-pipeline", reason: "timeout" }]` y los demás repos aparecen completos

### Requirement: Resumen sin repos leídos
Con git disponible y 0 repos leídos, el resumen SHALL tener `gitAvailable = true`, todos los recuentos a 0, costes medios nulos, listas vacías y `skipped` con lo omitido.

#### Scenario: Ningún repo legible
- **WHEN** ningún proyecto del filtro es un repo legible
- **THEN** el resumen es vacío con `gitAvailable = true` y `repos = 0`

### Requirement: Rama por defecto
La rama por defecto de cada repo SHALL ser, por orden: la rama a la que apunta `origin/HEAD` (sin el prefijo `origin/`) si existe como rama local; si no, la primera que exista de `main` y `master`; si no, la rama actual si no está en HEAD separado. Sin rama por defecto, ninguna rama SHALL marcarse como fusionada. La rama por defecto no SHALL aparecer en la tabla de ramas ni en los KPIs de ramas, pero sus commits SHALL contar en `commits`, `daily` y `commitsLatest`.

#### Scenario: Sin origin
- **GIVEN** un repo sin `origin/HEAD` con ramas locales `master` y `feat/x`
- **WHEN** se pide el resumen de Git
- **THEN** `master` es la rama por defecto y no aparece en la tabla de ramas

### Requirement: Commits del periodo
Los commits SHALL ser los commits sin merge de las ramas locales con fecha de commit dentro del periodo, cuyo email de autor coincide sin distinguir mayúsculas con el `user.email` configurado en el repo; si no hay `user.email`, se conservan todos los autores. Los commits SHALL deduplicarse por hash; `shortHash` SHALL ser los 7 primeros caracteres y `ts` la fecha de commit en epoch ms.

#### Scenario: Autor ajeno
- **GIVEN** `user.email = yo@x.com` y un commit de `otro@x.com` en el periodo
- **WHEN** se pide el resumen de Git
- **THEN** ese commit no cuenta

#### Scenario: Email con distinta capitalización
- **GIVEN** `user.email = yo@x.com` y un commit de `Yo@X.com`
- **WHEN** se pide el resumen de Git
- **THEN** el commit cuenta

### Requirement: Atribución de commit a rama
Cada commit SHALL atribuirse a exactamente una rama local o a ninguna, según el nombre que git asigna al commit respecto a las ramas locales, sin sufijos de ancestro (`~N`, `^N`). Un commit sin nombre SHALL tener `branch = null`.

#### Scenario: Atribución por nombre de rama
- **GIVEN** git nombra a `c1` como `feat/a~1`, a `c2` como `feat/a` y a `c3` como `undefined`
- **WHEN** se pide el resumen de Git
- **THEN** `c1` y `c2` pertenecen a `feat/a` y `c3` tiene `branch = null`

### Requirement: Estado de rama
El estado de una rama B no por defecto SHALL ser `merged` si existe rama por defecto D y B es ancestro de D; si no, `abandoned` si la fecha de commit de la punta de B es anterior a `now − 30 días` (exactamente 30 días aún es `active`); si no, `active`.

#### Scenario: Estados con now = 12 dic 2026 12:00
- **GIVEN** `fix/auth` es ancestro de `main` con punta el 6 dic; `spike/streaming` no lo es y su punta es el 11 nov 12:00; `spike/old` no lo es y su punta es el 11 nov 11:59
- **WHEN** se pide el resumen de Git
- **THEN** `fix/auth` es `merged`, `spike/streaming` es `active` y `spike/old` es `abandoned`

### Requirement: Coste por rama
El coste SHALL salir de las llamadas de las sesiones del repo con rama registrada. El filtro de agentes y proyectos SHALL aplicarse a las sesiones y el periodo a la fecha de las llamadas. `costUsd` de una rama SHALL ser la suma del coste de las llamadas del periodo de sus sesiones, y `commits` el número de commits del periodo atribuidos a ella.

#### Scenario: Filtro de agentes
- **GIVEN** commits en `feat/a` y sesiones de Claude Code ($2) y Codex ($3) en esa rama
- **WHEN** el filtro tiene `agents = ["codex"]`
- **THEN** la fila `feat/a` tiene `costUsd = 3` y sus `commits` no cambian

### Requirement: Sesiones y actividad por rama
`sessions` de una rama SHALL ser el número de sesiones principales (no subagentes) con al menos una llamada en el periodo; `firstTs`/`lastTs` SHALL ser el mínimo/máximo entre las fechas de esas llamadas y las de los commits del periodo atribuidos a la rama.

#### Scenario: Subagentes no cuentan como sesión
- **GIVEN** una sesión principal y un subagente con llamadas en `feat/a`
- **WHEN** se pide el resumen de Git
- **THEN** `sessions = 1` y el coste incluye las llamadas de ambos

### Requirement: Tabla de ramas calculada
La tabla SHALL incluir las ramas locales no por defecto con al menos un commit atribuido o una sesión con llamadas en el periodo; las ramas de sesiones que no existen como rama local SHALL excluirse. Orden: `costUsd` descendente, después `lastTs` descendente, después `branch` ascendente.

#### Scenario: Rama borrada
- **GIVEN** sesiones con llamadas en `feat/borrada`, que no existe como rama local
- **WHEN** se pide el resumen de Git
- **THEN** `feat/borrada` no aparece en la tabla

### Requirement: KPIs de commits y ramas
`commits` SHALL ser el total de commits del periodo; `commitsPerDay` = `commits / días` redondeado a 1 decimal, con `días` = nº de días locales del periodo en la zona `tz` (sin inicio de periodo, desde el día del commit o llamada más antiguos considerados; mínimo 1); `activeBranches`, `mergedBranches` y `abandonedBranches` SHALL ser las filas de la tabla por estado.

#### Scenario: Media diaria
- **GIVEN** 15 commits en un periodo de 7 días locales
- **WHEN** se pide el resumen de Git
- **THEN** `commitsPerDay = 2.1`

### Requirement: KPIs de coste medio
`costPerCommitUsd` SHALL ser el coste de todas las llamadas del periodo de las sesiones de los repos leídos (con o sin rama) dividido entre `commits`, nulo si `commits = 0`. `costPerMergedBranchUsd` SHALL ser la media, sobre las filas `merged`, del coste de todas las llamadas (sin límite de periodo) de las sesiones de esa rama con fecha ≤ la fecha de la punta de la rama, nulo si no hay filas `merged`.

#### Scenario: Sin commits en el periodo
- **GIVEN** repos leídos con sesiones pero 0 commits del usuario en el periodo
- **WHEN** se pide el resumen de Git
- **THEN** `commits = 0`, `costPerCommitUsd = null` y `daily` tiene todos los días del periodo con `commits = 0`

### Requirement: Serie diaria de Git
`daily` SHALL tener un punto por día local (`tz`, inicio del día en epoch ms) del periodo en orden ascendente, incluidos los días sin datos, con `commits` por fecha local del commit y `costUsd` = coste de las llamadas de ese día de las sesiones de los repos leídos. Sin inicio de periodo, la serie SHALL empezar en el primer día con commit o llamada considerados.

#### Scenario: Día sin actividad
- **GIVEN** un periodo de 7 días con actividad solo en 2
- **WHEN** se pide el resumen de Git
- **THEN** `daily` tiene 7 puntos y 5 de ellos con 0 commits y 0 USD

### Requirement: Últimos commits con coste
`commitsLatest` SHALL contener los 50 commits más recientes del periodo (fecha descendente, desempate por hash ascendente). El coste de un commit C de la rama B SHALL ser la suma del coste de las llamadas de sesiones de B en el mismo repo con fecha en el intervalo (fecha del primer padre de C, fecha de C]; sin padre, (−∞, fecha de C]. Si ninguna llamada cae en la ventana o `branch = null`, `costUsd` SHALL ser nulo; si hay llamadas que suman 0, `costUsd = 0`.

#### Scenario: Atribución y coste de commits
- **GIVEN** repo `atlas-api` con rama por defecto `main` y llamadas de sesiones en `feat/a` a las 10:05 ($0.40), 10:30 ($0.60) y 11:10 ($1.00); `c1` (padre a las 09:00) a las 10:20 en `feat/a`; `c2` (padre `c1`) a las 11:30 en `feat/a`; `c3` (padre a las 08:00) a las 09:30 sin rama
- **WHEN** se pide el resumen de Git
- **THEN** `c1.costUsd = 0.40`, `c2.costUsd = 1.60` y `c3.costUsd = null`

#### Scenario: Llamadas que suman cero
- **GIVEN** un commit de `feat/a` cuya ventana solo contiene llamadas de coste 0
- **WHEN** se pide el resumen de Git
- **THEN** su `costUsd` es 0, no nulo

### Requirement: Rendimiento del resumen de Git
Para 10 repos con 5 000 commits en el periodo, el cálculo del resumen (con git simulado y base en memoria) SHALL tardar menos de 500 ms, y el número de invocaciones de git por repo SHALL ser ≤ 8 + ⌈commits/200⌉ × 2.

#### Scenario: Carga grande
- **GIVEN** 10 repos con 5 000 commits en el periodo
- **WHEN** se calcula el resumen
- **THEN** tarda menos de 500 ms y no supera el límite de invocaciones por repo

### Requirement: Resumen de Git por MCP
El servidor MCP SHALL ofrecer la herramienta `get_git_overview` con el mismo filtro que el resto de herramientas, que devuelve el resumen de Git con la zona horaria del sistema.

#### Scenario: Herramienta listada
- **WHEN** un cliente MCP pide la lista de herramientas
- **THEN** aparece `get_git_overview` con su esquema de entrada
