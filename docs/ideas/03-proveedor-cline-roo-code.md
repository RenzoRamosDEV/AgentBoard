# Idea 03: nuevo proveedor para Cline y Roo Code

## Problema

AgentBoard cubre siete agentes de terminal y de CLI, pero mucha gente trabaja dentro del editor con extensiones como Cline o Roo Code en VS Code. Ese gasto no aparece en ningún apartado, así que el coste total del mes queda infravalorado y la comparación entre agentes es injusta: parece que solo se gasta en la terminal cuando una parte ocurre en el editor, sin sesiones ni modelos visibles en el panel.

## Propuesta

Añadir un proveedor más, con el mismo patrón que los actuales en `providers/`, que lea en solo lectura los datos que Cline y Roo Code ya guardan en la carpeta de datos de VS Code (globalStorage de la extensión, con el historial de tareas y sus registros de uso de API por tarea). Cada tarea se mapea a la sesión común: modelo, tokens de entrada y salida, caché cuando la extensión lo anote, coste cuando lo traiga y, si no, coste calculado con el catálogo de precios como en el resto. El agente aparecería en la lista si la extensión está instalada aunque aún no tenga tareas, igual que hoy. Primera entrega solo Cline; Roo Code, que comparte origen, como segundo paso del mismo proveedor si su formato lo permite sin duplicar el parser.

## Cómo se vería

```text
┌ By Agent ───────────────── periodo: 30d ─┐
│  Agente        Coste   Llamadas  Sesiones │
│  Claude Code   $24,10     1.204        38 │
│  Codex         $ 9,80       512        21 │
│  Cline (nuevo) $ 6,30       188        14 │
│  OpenCode      $ 4,20       301        12 │
│                                           │
│  Filtro superior: [x] Cline  [x] Codex …  │
└───────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Es exactamente la promesa del README —reunir lo que hacen los agentes y cuánto cuestan leyendo los logs que ya tienen en el ordenador— aplicada a dos agentes que faltan. Encaja en la arquitectura de un módulo por agente sin tocar consultas, precios ni interfaz salvo la lista de agentes, y mantiene las reglas de la casa: solo lectura, sin claves de API, sin red y sin guardar texto de prompts ni respuestas, solo los agregados que ya se guardan del resto.

## Coste aproximado

M

## Riesgos

- El formato de globalStorage es interno de cada extensión y puede cambiar sin aviso; el parser debe ignorar tareas ilegibles sin romper la ingesta del resto, como ya se hace con carpetas ilegibles.
- Cline y Roo Code comparten raíz (Roo es un fork), así que hay que deduplicar bien por identificador de tarea para no contar dos veces lo mismo si están ambas instaladas.
- Si la extensión no anota el modelo en tareas antiguas, esas llamadas quedarán sin precio; deben marcarse como el resto de modelos sin precio, no estimarse en silencio.
