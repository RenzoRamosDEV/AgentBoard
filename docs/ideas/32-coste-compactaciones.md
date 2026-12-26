# Idea 32: cuánto cuestan las compactaciones

## Problema

Hay un aviso cuando una sesión acumula tres o más compactaciones de contexto, y Proyectos muestra cuántas hubo, pero nadie dice cuánto dinero se va en ellas. Cada compactación obliga a resumir y releer contexto, y ese trabajo aparece mezclado en el coste de la sesión sin distinguirse. Sin la cifra, «hay muchas compactaciones» se lee como curiosidad y no como un gasto que se podría reducir empezando sesiones nuevas antes.

## Propuesta

Un bloque «Compactaciones» que cuantifica su peso en el filtro actual: número de compactaciones, coste estimado de las llamadas de resumen y relectura que las rodean y qué porcentaje del gasto representan, desglosado por proyecto y por modelo. Al abrirlo, la lista de sesiones con más compactaciones enlaza a su detalle, donde ya se marcan sobre el coste acumulado. El cálculo debe nombrarse «asociado a compactaciones», no exacto: suma las llamadas marcadas como compactación y la primera llamada tras cada una, y lo explica en una nota. Si un agente no marca compactaciones, su fila dice «sin datos de compactación» en vez de cero.

## Cómo se vería

```text
┌ Compactaciones ────────────── periodo: 30d ──────┐
│  42 compactaciones · $3,60 asociado (6 % gasto)  │
│  Proyecto      Compact.  Coste asoc.   % sesión  │
│  AgentBoard        18      $1,90         9 %     │
│  TiendaWeb         11      $0,90         5 %     │
│  Por modelo: sonnet-5 $2,40 · opus $1,20         │
│  [Sesiones con más compactaciones →]             │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Las compactaciones ya son un dato propio: se marcan en el detalle de sesión, se cuentan por proyecto y disparan un aviso propio en el panel y por MCP. Esto solo les pone precio estimado con las mismas llamadas ya ingeridas y los mismos precios del catálogo, para convertir el aviso en una decisión («me compensa partir la sesión»). Es local, sin red nueva y sin leer texto de prompts: solo suma llamadas ya clasificadas.

## Coste aproximado

M

## Riesgos

- Atribuir llamadas a una compactación es una aproximación; sin la nota de «asociado» y el criterio visible, la cifra parecerá exacta y no lo es.
- Un agente que no marque compactaciones no debe figurar a cero, porque se leería como eficiencia y sería ausencia de dato.
- Si el coste asociado se suma en otra parte como ahorro potencial, debe evitarse prometer que evitar la compactación ahorra todo eso: parte del contexto habría que pagarlo igual.
