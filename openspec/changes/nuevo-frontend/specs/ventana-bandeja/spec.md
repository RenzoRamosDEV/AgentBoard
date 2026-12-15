## Purpose

Ventana emergente de la bandeja del sistema que muestra de un vistazo el gasto de hoy, su ritmo, los proyectos que más gastan hoy y el presupuesto diario, con acceso a la ventana principal.

## ADDED Requirements

### Requirement: Contenido de la ventana de la bandeja
La ventana de la bandeja SHALL medir 360 × 480 px y mostrar: cabecera con el logotipo y «Actualizado hace {tiempo}»; «Gasto de hoy · {fecha}» con la cifra en el color de acento; el ritmo «{$}/h ahora» y la variación frente a ayer; el gasto por horas de hoy; los 3 proyectos con más gasto hoy; el presupuesto diario si existe; y «Abrir AgentBoard».

#### Scenario: Sin presupuesto diario
- **WHEN** no hay presupuesto diario
- **THEN** la ventana no muestra el bloque de presupuesto diario

#### Scenario: Sin proyecto
- **WHEN** uno de los 3 proyectos de hoy son sesiones sin proyecto
- **THEN** aparece como «(sin proyecto)»

### Requirement: Comportamiento de la ventana de la bandeja
La ventana de la bandeja SHALL usar el mismo idioma y acento que la app, refrescarse al recibir datos cambiados y al mostrarse, y «Abrir AgentBoard» SHALL mostrar la ventana principal y ocultar la de la bandeja.

#### Scenario: Abrir la app
- **WHEN** se pulsa «Abrir AgentBoard»
- **THEN** se muestra la ventana principal y se oculta la de la bandeja
