# Idea 16: cierre de mes guardado y consultable

## Problema

El gasto se consulta siempre «en vivo» sobre los logs y la caché, pero un mes cerrado no queda congelado en ningún sitio: si un agente rota logs, cambia el catálogo de precios o se reconstruye la caché, el «cuánto gasté en octubre» de hoy puede no coincidir con el que se vio en su día. Quien lleva un control mensual no tiene una foto fija que guardar, comparar entre meses o enseñar sin abrir la app en ese momento.

## Propuesta

Al terminar un mes —o cuando la persona pulse «Cerrar mes»—, AgentBoard guarda una foto fija y pequeña del mes: totales por agente, modelo y proyecto, sesiones, tokens, cache hit y presupuestos frente a su resultado, calculada en ese momento. Los cierres se guardan en la carpeta de datos como un archivo propio (no en la caché reconstruible, para que sobrevivirlo sea deliberado) y se consultan en un apartado «Cierres» que compara meses guardados entre sí. Cada cierre se puede guardar también como Markdown en la carpeta que se elija. Si el catálogo de precios cambia después, el cierre no se recalcula: dice la fecha en que se cerró y con qué cifras quedó.

## Cómo se vería

```text
┌ Cierres de mes ──────────────────────────────────┐
│  Mes        Coste  Sesiones  Caché  Presupuesto  │
│  2026-10    $54,20      121    81 %   $60 ✓      │
│  2026-11    $61,80      133    79 %   $60 ✗      │
│  2026-12*   $38,10       87    83 %   en curso…  │
│   * diciembre aún no cerrado [Cerrar ahora]      │
│  Al abrir un mes: detalle por agente/modelo…     │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La app ya vive por meses: presupuesto mensual, proyección a fin de mes y gasto del mes en la bandeja. El cierre convierte ese mes que pasa en un registro que queda, distinto de un informe semanal que se regenera: es una foto deliberada y estable, útil justo porque el resto del sistema es reconstruible y puede cambiar. Todo se guarda en local, en un archivo de la persona, sin cuentas ni nube.

## Coste aproximado

M

## Riesgos

- Guardar el cierre fuera de la caché obliga a decidir qué pasa con «Reconstruir caché» y «Solo memoria»: los cierres deben sobrevivir solo si la persona no los borra, y el ajuste debe decirlo.
- Un mes cerrado con modelos sin precio quedará infravalorado para siempre; el cierre debe anotar «total parcial» si lo era al cerrarse.
- Cerrar dos veces el mismo mes no debe duplicar: o sustituye avisando o se bloquea con la fecha del primer cierre visible.
