# Idea 19: panel de calidad y cobertura del dato

## Problema

Todas las cifras del panel parecen igual de fiables, pero no lo son: un modelo sin precio deja el total parcial, un agente puede tener un log ilegible o cambiado de formato y Muse Code puede traer llamadas sin modelo. Hoy eso se insinúa en avisos sueltos («modelos sin precio»), sin un sitio que diga por agente cuántos datos se leyeron bien, qué falta y si el total del Resumen es completo o parcial, así que una caída silenciosa de cobertura se confunde con un descenso real del gasto.

## Propuesta

Un apartado «Calidad del dato» que, por agente, muestra la cobertura del periodo: sesiones y llamadas leídas, cuántas quedaron sin modelo o sin precio, archivos que no se pudieron leer o cuyo formato no se reconoció (contados, sin su contenido) y la fecha de la última lectura buena. Arriba, un veredicto honesto del filtro actual: «Total completo» o «Total parcial: el 6 % de las llamadas no tiene precio (Codex)», enlazando cada causa a su detalle. El servidor MCP lo expone en `get_data_info` como campos de cobertura, para que un agente que cita una cifra pueda decir si era parcial. Todo se calcula de contadores que la ingesta ya produce; ningún log nuevo se lee solo para este panel.

## Cómo se vería

```text
┌ Calidad del dato ─────────── periodo: 30d ───────┐
│  ⚠ Total parcial: 6 % de llamadas sin precio     │
│  Agente       Leídas  Sin precio  Sin modelo  OK │
│  Claude Code   1.204        0          0    hace… │
│  Codex           512       31          0    hace… │
│  Muse Code     180        0         42 ← modelo │
│  2 archivos no se pudieron leer (sin contenido)  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La caché promete ser fiel a los logs —si un log desaparece o encoge, sus datos se retiran— y los avisos ya señalan modelos sin precio o agentes sin uso por separado. Este panel junta esa honestidad en un solo sitio consultable antes de creerse una bajada de gasto, y le da al MCP la misma cautela que ya da la interfaz. No cambia ninguna cifra: dice cuánto se puede fiar uno de ellas, que es distinto de diagnosticar rendimiento o de ver privacidad.

## Coste aproximado

M

## Riesgos

- Contar «archivos ilegibles» no debe convertirse en guardar su contenido ni sus rutas completas; basta agente, número y motivo genérico (permiso, formato).
- El porcentaje «sin precio» sobre llamadas puede ocultar que son justo las caras; conviene acompañarlo del coste conocido y decir que el resto es desconocido, no cero.
- Si un proveedor cambia de formato, la cobertura caerá a cero de golpe: el panel debe distinguir «sin sesiones en el periodo» de «instalado pero ilegible», o alarmará en vano tras cada actualización del agente.
