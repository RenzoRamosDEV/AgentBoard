# Idea 22: matriz de coste por proyecto y agente

## Problema

By Agent dice cuánto cuesta cada agente en total y By Project cuánto cuesta cada proyecto, pero no cruzan: no se ve si un proyecto se encarece solo con un agente, si un agente se usa en todas partes o si el reparto es uniforme. Quien decide «en este repo usaré el agente barato» tiene que abrir proyecto por proyecto y anotar a mano lo que una sola tabla cruzada mostraría al instante.

## Propuesta

Un apartado nuevo «Proyecto × Agente» con una matriz: filas de proyecto, columnas de agente y en cada celda el coste del periodo con el filtro actual, además de sesiones al pasar el ratón o al enfocar. La celda más cara de cada fila se resalta en texto (no solo en color) y los totales de fila y columna cierran la tabla, que debe sumar lo mismo que By Agent y By Project para el mismo filtro. Pulsar una celda lleva al detalle del proyecto ya filtrado por ese agente. Proyectos sin actividad y agentes sin uso en el periodo no generan filas ni columnas vacías.

## Cómo se vería

```text
┌ Proyecto × Agente ───────── periodo: 30d ────────┐
│               Claude   Codex  OpenCode   Total   │
│  AgentBoard    $18,20  $4,10     $1,20   $23,50  │
│  TiendaWeb     $ 6,40  $9,80*    —       $16,20  │
│  Scripts       $ 1,10    —     $0,90     $ 2,00  │
│  Total         $25,70  $13,90  $2,10     $41,70  │
│   * celda más cara de su fila · clic: filtrar    │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los dos datos ya existen por separado y comparten el filtro común, así que la matriz es presentar el cruce que las consultas agregadas ya pueden agrupar por proyecto y agente a la vez. Responde a una decisión habitual —qué agente usar en cada repo— sin exportar ni anotar fuera, todo en local. No sustituye a By Agent ni a By Project: es la vista que falta entre ambas, enlazada a sus detalles.

## Coste aproximado

S

## Riesgos

- Con muchos proyectos y siete agentes la tabla se ensancha; debe ordenar por coste total y limitar a los proyectos con gasto, con «ver todos» explícito.
- El resaltado no puede depender solo del color (accesibilidad): asterisco o negrita y una leyenda que lo explique.
- Una celda debe respetar «sin proyecto» (`no_project`) como fila propia cuando el filtro la incluye, o los totales no cuadrarán con By Agent.
