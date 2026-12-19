# Idea 06: cascada del coste dentro de una sesión

## Problema

El detalle de una sesión muestra el coste acumulado llamada a llamada y la lista de turnos, pero no responde de un vistazo «¿en qué paso se fue el dinero?»: hay que sumar mentalmente turnos, herramientas y compactaciones para descubrir que, por ejemplo, tres reintentos de un test o una compactación tardía explican la mitad de la sesión más cara de la semana.

## Propuesta

Añadir al detalle de sesión una vista en cascada (waterfall): una barra por paso en orden —turno, llamada o bloque de herramientas— cuyo ancho es su coste, encadenadas de izquierda a derecha hasta el total de la sesión. Las compactaciones se pintan como un escalón marcado y los pasos con error en el color de error ya usado en Tools. Al pasar el ratón o al enfocar con teclado, cada barra dice paso, modelo, tokens y coste; al pulsarla se desplaza la lista de turnos hasta ese paso. Un interruptor «Acumulado / Cascada» junto al gráfico actual permite cambiar sin perder el sitio, y por defecto se abre como hoy.

## Cómo se vería

```text
┌ Sesión · coste $2,84 ───── [Acumulado | Cascada] ┐
│ turno 1 explorar  ███ $0,21                      │
│ turno 2 editar    ██████ $0,48                   │
│ ⚠ compactación    ██ $0,19                       │
│ turno 3 tests ✗   █████████ $0,86  ← el más caro │
│ turno 4 tests     ████ $0,35                     │
│ turno 5 responder █ $0,12 …        Total $2,84   │
│  Al pulsar una barra: la lista salta a ese turno │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La sesión ya es la unidad que la persona abre para entender un gasto concreto —desde Proyectos, desde «Hoy en directo» o desde el aviso de sesión cara— y ya guarda turnos, herramientas, p50/p95 y compactaciones. La cascada solo cambia la representación de esos mismos datos para hacer visible el paso caro sin sumar a mano, reutiliza el detalle existente y se calcula en local con lo ya ingerido. No compara sesiones entre sí (eso sería otro frente); explica una sola, que es la pregunta inmediata al abrirla.

## Coste aproximado

S

## Riesgos

- Con cientos de llamadas la cascada se vuelve ilegible; hay que agrupar los pasos menores en «otros 42 pasos, $0,31» por debajo de un umbral visible.
- El ancho proporcional exagera pasos pequeños junto a uno enorme; la etiqueta con el importe debe ir siempre, no solo al pasar el ratón.
- Agrupar por turno o por llamada cambia la lectura; la primera entrega debe fijar una sola agrupación (por turno) y decirlo en el título de la vista.
