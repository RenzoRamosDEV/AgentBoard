# Idea 23: buscador global de sesiones por comando

## Problema

Las sesiones solo se encuentran entrando en su proyecto o desde «recientes» en Ctrl K. Si recuerdas el síntoma y no el proyecto —«aquella sesión donde `cargo test` no paraba de fallar», «la que usó tal servidor MCP»—, no hay forma de dar con ella: Tools y Shell Commands agregan totales del periodo, pero no llevan a las sesiones concretas donde pasó. El historial está ingerido y aun así es inencontrable por lo que ocurrió dentro.

## Propuesta

Un explorador global de sesiones con filtros combinables sobre datos que ya se guardan: texto de comando o herramienta (por nombre, nunca por el texto de los prompts), servidor MCP, modelo, actividad, con errores o sin ellos, coste mínimo y rango de fechas, además de los filtros de siempre de agente y proyecto. Cada resultado muestra proyecto, fecha, coste, actividad dominante y por qué coincide («`cargo test` ×6, 4 errores»), y abre el detalle de sesión ya situado en el primer turno coincidente. La búsqueda vive como vista propia enlazada desde Tools y Shell Commands («ver sesiones») para entrar ya filtrado por ese comando o herramienta.

## Cómo se vería

```text
┌ Buscar sesiones ─────────────────────────────────┐
│  Comando/herramienta: [cargo test    ] [x] errores│
│  Modelo: [todos ▾]  Coste desde: [$0,50]         │
│                                                  │
│  AgentBoard · 12 dic 11:03 · $2,10 · debugging   │
│   coincide: cargo test ×6 (4 errores) → abrir    │
│  TiendaWeb · 09 dic 18:22 · $0,80 · testing      │
│   coincide: cargo test ×3 (1 error) → abrir      │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La ingesta ya clasifica turnos por actividad, ya agregaría herramientas y comandos con sus errores y ya abre sesiones en su detalle; esto solo permite llegar a la sesión desde el síntoma en vez de desde el proyecto. Respeta la línea de privacidad del proyecto: busca sobre nombres de herramienta, comandos y metadatos ya agregados, sin guardar ni indexar el texto de prompts ni respuestas. Todo ocurre sobre la caché local, sin red.

## Coste aproximado

M

## Riesgos

- Buscar por comando puede tentar a indexar líneas completas con rutas o secretos; deben reutilizarse los comandos ya normalizados y agregados por Shell Commands, sin guardar texto nuevo.
- Sin límite de resultados, un comando común devolvería cientos de sesiones; hay que paginar por coste o fecha y decir cuántas coinciden en total.
- Saltar «al primer turno coincidente» exige localizar turnos de forma estable tras una relectura; si no se encuentra, se abre la sesión sin saltar y se avisa.
