# Idea 45: coste por tipo de archivo editado

## Problema

AgentBoard reparte el gasto por proyecto, actividad y modelo, pero no por el tipo de trabajo sobre el código: no se sabe si el dinero se va editando Rust, TypeScript, pruebas o documentación. Cada turno sabe que editó, y las herramientas registran sobre qué archivos, pero eso no se agrega por extensión en ningún apartado. Sin esa lectura, un proyecto mixto no puede decir qué parte de su coste es backend, interfaz o documentación.

## Propuesta

Un apartado «Tipos de archivo» que agrega los turnos con ediciones por extensión del archivo editado (`.rs`, `.ts`, `.md`, sin conservar nunca la ruta ni el nombre): número de turnos de edición, coste de esos turnos y porcentaje 1-shot, con el filtro común de periodo, agente y proyecto. Si un turno edita varios tipos, cuenta en el principal y se anota el criterio; los turnos sin edición no aparecen. No se guarda ninguna ruta en la caché: la ingesta extrae solo la extensión y descarta el resto, igual que no guarda el texto de los prompts.

## Cómo se vería

```text
┌ Tipos de archivo ──────────── periodo: 30d ──────┐
│  Ext.  Turnos edición  Coste turnos   1-shot     │
│  .rs          312          $9,80        89 %     │
│  .tsx         208          $6,40        92 %     │
│  .md           54          $0,90        96 %     │
│  .json         31          $0,40        81 %     │
│  Solo la extensión: sin rutas ni nombres         │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los turnos ya se clasifican por actividad y ya saben si hubo ediciones, y la latencia y el coste por turno ya se calculan para la sesión. Agregar el coste de esos turnos por extensión es una clave más sobre los mismos datos, coherente con no almacenar contenido sensible: la extensión es un metadato inocuo comparado con la ruta completa. Ayuda a entender en qué lenguaje se concentra el gasto dentro de cada proyecto, sin servicios externos.

## Coste aproximado

M

## Riesgos

- Atribuir el coste entero del turno al tipo principal es una aproximación cuando se editan varios archivos; el apartado debe declararlo y no presentarse como coste por archivo.
- No todos los agentes registran la ruta en sus herramientas igual; donde no conste, ese turno no entra y debe contarse la cobertura, no un cero.
- Extensiones exóticas o generadas (`.lock`, mapas) pueden ensuciar la tabla; una lista «otros» con umbral mantiene la lectura limpia sin ocultar el total.
