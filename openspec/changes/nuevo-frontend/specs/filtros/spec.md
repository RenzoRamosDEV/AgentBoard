## ADDED Requirements

### Requirement: Selector de periodo en la barra superior
La barra superior SHALL ofrecer los periodos con etiquetas cortas «Hoy · 7 d · 30 d · 60 d · 90 d · Todo», con el nombre completo en su tooltip y etiqueta accesible, el seleccionado resaltado con el acento, y recordar el periodo elegido en el equipo.

#### Scenario: Nombre completo
- **WHEN** se pasa el cursor por «7 d»
- **THEN** el tooltip dice «7 días»

### Requirement: Rango personalizado
El selector de periodo SHALL ofrecer un rango personalizado con fecha «Desde» y «Hasta» (ambas incluidas, en hora local) y «Aplicar rango», deshabilitado si falta una fecha o Desde es posterior a Hasta. Con rango personalizado ningún periodo corto aparece seleccionado y no hay periodo anterior.

#### Scenario: Aplicar rango
- **WHEN** se aplica Desde 1 dic 2026 y Hasta 3 dic 2026
- **THEN** los datos cubren desde el 1 dic a las 00:00 locales hasta el 4 dic a las 00:00 locales, sin incluirlo

#### Scenario: Rango inválido
- **WHEN** Desde es 5 dic y Hasta 3 dic
- **THEN** «Aplicar rango» está deshabilitado

### Requirement: Filtros de agentes y proyectos en la barra superior
Los filtros de agentes y de proyectos SHALL ser menús con casillas y «Seleccionar todos», resumidos en el botón como «{n} agentes» / «{n} proyectos» o «Todos los…» sin ocultos y con hasta 5 puntos de color. El de proyectos SHALL permitir buscar. Un agente o proyecto nuevo SHALL aparecer incluido.

#### Scenario: Ocultar un agente
- **WHEN** de 5 agentes se desmarca Codex
- **THEN** el botón dice «4 agentes» y los datos excluyen Codex

## REMOVED Requirements

### Requirement: Agentes y proyectos auto-detectados
**Reason**: Los agentes y proyectos se filtran desde la barra superior, no desde la barra lateral.
**Migration**: Ver «Filtros de agentes y proyectos en la barra superior».

### Requirement: Información de datos
**Reason**: La barra lateral solo indica los archivos vigilados.
**Migration**: Ver «Pie de la barra lateral» en `interfaz`.
