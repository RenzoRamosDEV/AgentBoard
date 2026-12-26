# Idea 30: marcadores de cambios en el gráfico diario

## Problema

El gráfico diario muestra un pico o una bajada, pero semanas después nadie recuerda por qué: «ese día cambié el modelo por defecto», «ahí empecé el refactor grande». Sin esa anotación, el histórico se mira sin contexto y se sacan conclusiones equivocadas, atribuyendo al azar lo que fue una decisión. Hoy no se puede dejar ni una nota sobre el gráfico sin salir a un cuaderno externo que luego no se encuentra.

## Propuesta

Permitir dejar marcadores locales sobre el gráfico diario: pulsar un día y «Añadir marcador» guarda una fecha con un texto corto (máximo de una línea larga) en un almacén propio, separado de la caché para que no se borre al reconstruir. Los marcadores se pintan como una línea fina con su texto al pasar el ratón o al enfocar, aparecen también en Daily Activity y se pueden editar y borrar. Ejemplos típicos precargados como sugerencia, nunca automáticos: «cambio a sonnet por defecto». Al comparar con el periodo anterior, el marcador ayuda a leer la línea discontinua: queda claro qué pasó entre ambos tramos. Nada se comparte ni se envía: es la memoria de la persona sobre su propio gráfico.

## Cómo se vería

```text
┌ Gasto diario ───────────────── periodo: 60d ─────┐
│      ╷ «cambio a sonnet»                         │
│  $ ──┤╱╲────╱▔╲___                               │
│      ╷      ╲____╱▔▔                             │
│  [pulsar un día] Añadir marcador · Editar · …    │
│                                                  │
│  Marcadores: 04 dic «cambio a sonnet» · 12 dic   │
│  «empieza refactor»                              │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El panel promete responder «en qué se me va el dinero», y el contexto de las decisiones es parte de esa respuesta: el dato ya se guarda día a día y el gráfico ya admite interacción con teclado para filtrar días. Los marcadores solo añaden la explicación que la máquina no puede saber, con un almacén pequeño y propio, como requieren las anotaciones que no salen de los logs. No etiquetan sesiones ni proyectos (que sería otro alcance): anotan fechas en la serie que todo el mundo mira primero.

## Coste aproximado

S

## Riesgos

- Si el marcador viviera en la caché, «Reconstruir caché» lo borraría en silencio; debe vivir con los ajustes y avisar de ello en la ayuda del marcador.
- Un marcador con texto libre puede acabar conteniendo datos que no deben salir en una captura; es texto local de la persona, pero la ayuda debe recomendar notas cortas y sin secretos.
- Con «solo el mes» en pantalla y marcadores de hace un año, la lista debe filtrarse al periodo visible para no prometer marcas que no se pueden pintar.
