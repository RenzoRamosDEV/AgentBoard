# Idea 12: árbol de subagentes dentro de una sesión

## Problema

Agent Types agrega los subagentes por agente y tipo, y un aviso dice si suman el 20 % del gasto, pero dentro de una sesión concreta no se ve la delegación: qué agente principal lanzó a quién, qué subagente salió caro y si un subagente lanzó a otros. Cuando una sesión cuesta el triple de lo esperado, la lista de turnos no revela que la causa fue una cadena de delegaciones.

## Propuesta

Añadir al detalle de sesión una vista «Subagentes» en árbol: el nodo raíz es la sesión, cada hijo es un subagente invocado con su tipo, modelo, llamadas, coste y duración, y los nietos son los que ese subagente haya lanzado, hasta la profundidad registrada en los logs. Cada nodo muestra también su porcentaje sobre el total de la sesión, y al pulsarlo se filtran los turnos de ese subagente. Si la sesión no tuvo subagentes, la vista no aparece. Los subagentes sin coste conocido por falta de precio se marcan como el resto, sin estimar en silencio.

## Cómo se vería

```text
┌ Sesión · Subagentes (total sesión $3,10) ────────┐
│  Sesión principal · sonnet-5          $1,20  39 % │
│  ├─ Explore · haiku                   $0,30  10 % │
│  ├─ Plan · sonnet-5                   $0,45  15 % │
│  └─ general-purpose · opus            $1,15  37 % │
│      └─ Explore · haiku               $0,20   6 % │
│  Al pulsar un nodo: turnos de ese subagente      │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los logs ya traen sesiones de subagente enlazadas —Muse Code guarda incluso `subagent/*/session.jsonl`— y Agent Types ya sabe agruparlos por tipo con su coste. El árbol solo cambia el alcance: de todo el periodo a una sesión, que es donde se investiga un susto de gasto. Reutiliza el detalle de sesión y sus turnos, se calcula en local y no necesita red ni permisos nuevos.

## Coste aproximado

M

## Riesgos

- No todos los agentes enlazan igual al padre; donde el enlace no conste, el subagente debe quedar en una lista «sin padre registrado» en vez de inventar la jerarquía.
- Delegaciones profundas o en bucle en logs dañados deben cortarse a una profundidad máxima visible, avisándolo, para no colgar la vista.
- El coste del padre y de los hijos no debe sumarse dos veces en el total de la sesión; el árbol reparte el total ya calculado, no lo recalcula sumando nodos.
