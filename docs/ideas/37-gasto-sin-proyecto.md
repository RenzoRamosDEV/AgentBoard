# Idea 37: radiografía del gasto sin proyecto

## Problema

Una parte del gasto cae «sin proyecto»: sesiones lanzadas desde el directorio personal, pruebas sueltas o carpetas que no son un repo. Ese resto queda dentro del total, pero no tiene dueño en By Project y nadie lo mira: puede ser un 3 % anecdótico o el segundo «proyecto» más caro del mes, invisible entre los que sí tienen nombre. Sin desglose, no se sabe si son experimentos, olvidos o trabajo real sin organizar.

## Propuesta

Tratar «Sin proyecto» como una fila de primera clase en By Project y en el Resumen cuando supere un porcentaje visible del gasto (por ejemplo el 5 %): al abrirla, un detalle propio con su desglose por agente, modelo y actividad, sus sesiones más caras y su evolución diaria. La fila dice siempre qué significa —«sesiones sin carpeta de proyecto reconocida»— y sugiere la acción que ya existe conceptualmente: trabajar desde la carpeta del proyecto para que quede atribuido. No se intenta adivinar el proyecto por el contenido ni se reasigna nada: se ilumina el cajón de sastre tal como es, con el filtro `no_project` que el MCP ya conoce llevado también a esta vista.

## Cómo se vería

```text
┌ By Project ────────────────── periodo: 30d ──────┐
│  Proyecto       Coste  Sesiones  Caché           │
│  AgentBoard     $23,50       61    82 %          │
│  ⚠ Sin proyecto  $9,40       34    71 %  (18 %)   │
│   al abrir: Codex $5,10 · sonnet $6,20 ·         │
│   actividad: exploración 60 % · sesiones caras → │
│  TiendaWeb      $16,20       48    79 %          │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los proyectos se detectan solos y se agrupan incluso por worktrees, así que lo que no encaja es un dato que la ingesta ya separa (el filtro `no_project` existe para MCP). Hacerlo visible con el mismo detalle que un proyecto normal cierra el agujero entre «todo atribuido» y la realidad de las sesiones sueltas, sin inventar atribuciones. Ayuda a que el mes siguiente el gasto nazca ya ordenado, que es mejorar el dato en origen desde la propia app.

## Coste aproximado

S

## Riesgos

- «Sin proyecto» mezcla causas (home, pruebas, rutas borradas); el detalle debe limitarse a desglosar, sin concluir que todo es desperdicio.
- Si se le da aspecto de error, quien hace pruebas legítimas se sentirá acusado; el tono debe ser informativo y el umbral de protagonismo, generoso.
- Al activar «Conservar el historial», sesiones de proyectos borrados podrían engordar esta fila; debe distinguirse «nunca tuvo proyecto» de «su proyecto ya no está», si el dato lo permite, y decirlo si no.
