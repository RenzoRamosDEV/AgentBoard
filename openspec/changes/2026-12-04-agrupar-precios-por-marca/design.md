# Design

## Context

- `src/views/Pricing.tsx` pinta una sola `DataTable` con los modelos importados sin guardar delante y después las filas del backend (los modelos con precio por defecto sin usar quedan ocultos tras un enlace).
- `pricing::list_prices` devuelve las filas ordenadas (sin precio, luego por llamadas) sin ninguna información de agente.
- El lector de OpenCode guarda el nombre sin proveedor (`opencode/big-pickle` queda como `big-pickle`), así que la marca «OpenCode» no se puede deducir del nombre.
- `daily_stats` tiene `(day, session_id, model)` y `sessions.agent_id` vale `opencode` en las sesiones de OpenCode.

## Goals / Non-Goals

**Goals:**

- Clasificación y orden como funciones puras, probadas sin montar la interfaz.
- No tocar la lectura de logs ni lo guardado: sin reconstruir la caché.

**Non-Goals:**

- Agrupar por marca «Por modelo», Top modelos o el servidor MCP.
- Nombres legibles para modelos GPT o Gemini en la tabla.
- Recordar entre reinicios qué grupos están plegados.
- Guardar el proveedor de cada llamada.

## Decisions

- **Uso desde OpenCode calculado al consultar.** `PriceRow` gana `opencode: bool`, a partir de los modelos distintos de `daily_stats` unidos a sesiones con `agent_id = 'opencode'`, sin aplicar el filtro (para que un modelo no cambie de grupo al cambiar de periodo). Se usa el agregado diario y no `calls` para que el coste de la consulta no crezca con cada llamada. Descartado: conservar el prefijo de proveedor en el nombre (rompe la búsqueda de precios y obliga a releer), una lista fija de nombres (hay que mantenerla) y un comando aparte (otra petición para la misma tabla).
- **Marca y orden en el frontend**, en un módulo nuevo `src/lib/modelBrand.ts`: es presentación y no cambia qué devuelve el resto del backend. Cada nombre se descompone en familia, versión (lista de números) y variante: `claude-…` con la misma forma que reconoce `modelName`; `gpt-X.Y[-variante]`, `oN[-variante]` y `codex-…` para OpenAI; para el resto, familia = texto anterior al primer número. Un nombre que no encaja se ordena por su texto, detrás de los que sí.
- **Una tabla por grupo** (cabecera pulsable con `aria-expanded` más una `DataTable` con las columnas actuales). Descartado: añadir filas de grupo a `DataTable`, porque toca el orden y la virtualización que usan otros apartados.
- **Arriba, tabla aparte sin cabecera de grupo** para los modelos sin precio y los modelos nuevos aún sin guardar; solo se pinta si tiene filas. «Completar precios» sigue llevando el foco ahí.
- **Plegado**: el componente guarda solo lo que el usuario ha pulsado. Un grupo está abierto si tiene borradores; si no, manda lo pulsado y, sin pulsar, si tiene llamadas.

## Risks / Trade-offs

- [Las cabeceras de columna se repiten en cada grupo] → Se acepta; las columnas tienen la misma plantilla y quedan alineadas.
- [Un modelo con un nombre no reconocido cae en *Otros* u *OpenCode*] → Es el comportamiento especificado; añadir una marca es una regla más en un solo módulo.
- [El campo nuevo cambia los golden de consultas, y `consultas_2m.txt` necesita `python3` para generar sus datos, que no está instalado en este equipo Windows] → La tarea 1.4 lo hace en un equipo con `python3`.
