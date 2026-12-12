## Purpose

Relaciona el gasto en IA con el trabajo en git de los proyectos locales: cuánto cuesta cada rama y cada commit, y cómo evolucionan commits y gasto día a día.

## ADDED Requirements

### Requirement: Contrato del resumen de Git
La app SHALL ofrecer a la interfaz, para el filtro activo y la zona horaria, un resumen de Git con: si git está disponible, repos leídos, commits, commits al día, ramas activas, fusionadas y abandonadas, coste medio por commit y por rama fusionada (nulos si no hay base), serie diaria de commits y gasto, tabla de ramas, 50 últimos commits y repos omitidos con su motivo.

#### Scenario: Forma estable
- **WHEN** la interfaz pide el resumen de Git
- **THEN** recibe todos esos campos, con listas vacías y nulos donde no hay datos

### Requirement: Resumen de Git vacío mientras no se leen repositorios
Mientras la lectura de repositorios no esté disponible, el resumen de Git SHALL indicar git disponible, 0 repos, 0 commits, ramas a 0, costes medios nulos y listas vacías.

#### Scenario: Sin lectura de repos
- **WHEN** se pide el resumen de Git antes de que exista la lectura de repositorios
- **THEN** se recibe el resumen vacío con 0 repos

### Requirement: Pantalla Git
Git SHALL mostrar el rango y el número de repositorios locales; los KPIs commits del periodo (con media diaria), ramas activas (con fusionadas y abandonadas), coste medio por commit y coste medio por rama fusionada («—» si son nulos); un gráfico de doble eje con commits en barras grises y gasto en IA en línea del acento; la tabla de ramas; y los últimos commits.

#### Scenario: Coste medio nulo
- **WHEN** no hay ramas fusionadas
- **THEN** el KPI de coste medio por rama fusionada muestra «—»

### Requirement: Tabla de ramas
La tabla de ramas SHALL mostrar proyecto, rama, commits, coste en IA, sesiones, primera y última actividad y el estado como chip: «Activa» en el acento, «Fusionada» en color de éxito y «Abandonada» en gris.

#### Scenario: Rama fusionada
- **WHEN** una rama tiene estado fusionada
- **THEN** su chip dice «Fusionada» en color de éxito

### Requirement: Últimos commits
La tabla de últimos commits SHALL mostrar hash corto, mensaje, rama, proyecto, fecha relativa («hoy 20:41», «ayer 17:20» o «11 dic 12:30») y coste en IA, o «sin sesiones» cuando no hubo sesiones en esa rama desde el commit anterior.

#### Scenario: Commit sin sesiones
- **WHEN** un commit no tiene coste asociado
- **THEN** su coste aparece como «sin sesiones» en gris tenue

### Requirement: Estados de la pantalla Git
Sin repos SHALL mostrarse «Ningún proyecto con repositorio git en este periodo» con su explicación y «Ampliar a 90 días» (oculto con 90 días o Todo). Sin git instalado, «No se encontró git en este equipo». Con repos omitidos, un aviso discreto «{n} repositorios no se pudieron leer» con la lista en su tooltip.

#### Scenario: Ampliar periodo
- **WHEN** no hay repos con 30 días y se pulsa «Ampliar a 90 días»
- **THEN** el periodo pasa a 90 días

#### Scenario: Git no instalado
- **WHEN** el resumen indica que git no está disponible
- **THEN** se muestra «No se encontró git en este equipo»
