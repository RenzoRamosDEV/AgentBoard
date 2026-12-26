# Idea 44: sesiones en paralelo durante el día

## Problema

«Hoy en directo» nombra una sesión activa o la última, pero el trabajo moderno con agentes suele ser en paralelo: dos o tres agentes gastan a la vez en proyectos distintos. Ese solape no se ve en ningún sitio: ni cuántas sesiones coincidieron, ni si el pico de la última hora fue un agente desbocado o tres trabajando bien. La suma del día esconde la concurrencia que explica el ritmo.

## Propuesta

En Hoy en directo, una franja de concurrencia del día: para cada tramo, cuántas sesiones estuvieron activas a la vez (máximo de hoy y a qué hora), con una línea fina que sube y baja según el solape. Al pasar el ratón o enfocar un pico, dice qué sesiones coincidían —proyecto, agente y coste hasta ese momento— y cada una enlaza a su detalle. Solo cuentan sesiones con actividad solapada según sus inicios, llamadas y fin registrado; una sesión abandonada abierta sin llamadas no infla el paralelo durante horas, y la franja lo aclara mostrando también «ahora: 2 en paralelo» cuando las haya.

## Cómo se vería

```text
┌ Hoy en directo ──────────────────────────────────┐
│  Sesiones a la vez: ▁▂▅▃▁   Máx. 3 · 11:20       │
│   Ahora: 2 en paralelo                           │
│   11:20 → AgentBoard (Codex, $0,40)              │
│           TiendaWeb (Claude, $0,85)               │
│           Scripts (OpenCode, $0,10)              │
│  (abajo, el gasto por hora y la sesión, como hoy)│
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El vigilante ya relee los logs al vuelo y Hoy en directo ya reúne gasto por hora, ritmo y sesión activa en cuanto hay actividad. La concurrencia es la dimensión temporal que falta para entender ese ritmo: no es un dato nuevo que buscar, son las marcas de inicio y actividad de sesiones que ya están ingeridas. Todo local y en vivo, enlazando a los mismos detalles de sesión de siempre.

## Coste aproximado

M

## Riesgos

- Definir «activa a la vez» por inicio y fin registrados puede contar como paralela una sesión pausada; debe exigirse actividad cercana en el tiempo y decir el criterio junto a la franja.
- Con historiales antiguos reingeridos, «ahora» no debe deducirse: el paralelo en vivo solo se afirma con la última relectura, como hace hoy la sesión activa.
- Tres sesiones del mismo agente en el mismo proyecto pueden ser subagentes; conviene no contar subagentes como sesiones paralelas independientes.
