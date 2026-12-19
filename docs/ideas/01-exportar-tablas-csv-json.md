# Idea 01: exportar cualquier tabla a CSV y JSON

## Problema

Quien quiere cruzar el gasto con una hoja de cálculo, un presupuesto del equipo o un script propio hoy solo puede copiar el resumen en Markdown desde el Resumen. Las tablas de Daily Activity, By Agent, By Project, By Model, Tools o Git no se pueden sacar de la app sin hacer capturas o copiar a mano, así que el dato queda encerrado en el panel aunque ya está calculado en local.

## Propuesta

Añadir un botón «Exportar» en cada apartado con tabla que guarde la vista actual —con el periodo, los agentes y los proyectos filtrados— en un archivo CSV y, como segunda opción, en JSON. El archivo se elige con el diálogo de guardar del sistema y no se envía a ningún sitio: se genera en la máquina a partir de las mismas consultas que pintan la tabla. El nombre sugerido incluye apartado y periodo, por ejemplo `agentboard-by-model-30d.csv`. En CSV, una fila por fila visible y una columna por columna visible, con los importes en USD con punto decimal para que cualquier hoja de cálculo los lea sin pelearse con la locale. En JSON, la misma información como lista de objetos más una cabecera con los filtros aplicados y la fecha de generación.

## Cómo se vería

```text
┌ By Model ──────────────── periodo: 30d ── [Exportar ▾] ┐
│  Modelo            Coste  Llamadas  Caché   1-shot     │
│  claude-sonnet-5   $18,40     842     81 %     92 %    │
│  gpt-5-codex       $ 9,10     410     74 %     88 %    │
│                                       ┌──────────────┐ │
│                                       │ Guardar CSV  │ │
│                                       │ Guardar JSON │ │
│                                       └──────────────┘ │
└────────────────────────────────────────────────────────┘
  → agentboard-by-model-30d.csv en la carpeta elegida
```

## Por qué encaja en AgentBoard

AgentBoard ya responde «cuánto y en qué» en pantalla; exportar es el paso natural para quien presupuesta fuera de la app o alimenta sus propios informes. Reutiliza el filtro común y las consultas agregadas que alimentan cada apartado, respeta el principio de que ningún dato sale de la máquina —el archivo lo crea y lo guarda la persona usuaria donde quiere— y no necesita red ni servicios externos. No duplica «Copiar resumen», que sigue siendo el atajo rápido en Markdown solo del Resumen.

## Coste aproximado

M

## Riesgos

- Exportar sin avisar cuando el total es parcial (por ejemplo, con modelos sin precio) puede dar cifras que parecen completas; la cabecera del archivo debe indicarlo.
- El CSV debe escapar bien comas, comillas y saltos de línea en nombres de proyecto o de comando, o se romperá en las hojas de cálculo.
- Hay que decidir si exporta solo lo visible tras paginar o todo el resultado filtrado; lo útil es todo lo filtrado, y conviene decirlo en el menú.
