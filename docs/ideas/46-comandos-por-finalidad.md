# Idea 46: comandos agrupados por su finalidad

## Problema

Shell Commands es una lista larga por comando concreto: `npm test`, `cargo test`, `pytest`… cada uno por su lado. Para responder «¿en qué se va el trabajo de terminal: en probar, construir, instalar o en git?» hay que sumar mentalmente decenas de filas parecidas. El detalle está, pero la categoría que la persona piensa —la finalidad— no aparece en ningún rollup.

## Propuesta

Sobre Shell Commands, un resumen por finalidad con reglas visibles y editables en la propia pantalla: Probar (`test`, `pytest`, `vitest`…), Construir (`build`, `cargo build`, `tsc`…), Instalar (`install`, `add`…), Git, Ejecutar (`run`, `dev`, servidores…) y Otros para lo no reconocido. Cada grupo suma llamadas, errores, tasa y coste asociado de sus comandos, y al abrirlo se despliegan los comandos que lo forman, que siguen enlazando como hoy. Las reglas viven como lista de patrones por grupo en los ajustes exportables; un comando dudoso va a Otros en vez de adivinarse. El MCP lo expone como agrupación opcional en `get_shell_commands` con el mismo nombre de grupo.

## Cómo se vería

```text
┌ Shell Commands · por finalidad ─── periodo: 30d ─┐
│  Finalidad   Llamadas  Errores   Coste asoc.     │
│  ▶ Probar        842      6 %       $4,20        │
│  ▶ Construir     310      2 %       $2,10        │
│  ▶ Git           205      1 %       $0,60        │
│  ▶ Instalar       44      9 %       $0,30        │
│  ▶ Otros         380      3 %       $1,10        │
│  (desplegar un grupo: sus comandos, como hoy)    │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Shell Commands ya normaliza y agrega comandos con errores y coste asociado, y ya excluye auxiliares en sus avisos; agrupar por finalidad es una segunda agregación sobre ese mismo dato, con reglas que la persona puede corregir cuando su caja de herramientas difiere. Todo local, sobre comandos ya guardados, y sin clasificar con servicios externos ni leer el contenido de los comandos más allá de su nombre normalizado.

## Coste aproximado

S

## Riesgos

- Toda clasificación por nombre tiene bordes (`run test` es probar y ejecutar); la regla visible y el destino Otros ante la duda deben mandar sobre el ingenio.
- Editar patrones puede reclasificar todo el historial de golpe; los grupos deben recalcularse con los filtros y avisar de que las cifras anteriores cambian de grupo, no de total.
- El total de grupos debe cuadrar con la lista sin agrupar, o la persona perderá la confianza en ambas vistas.
