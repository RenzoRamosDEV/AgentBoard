# Idea 36: coste declarado frente a coste calculado

## Problema

Los precios muestran el origen de cada tarifa, incluido «coste del agente» cuando el propio agente declara lo que costó una llamada. Pero nadie contrasta ese coste declarado con el calculado desde el catálogo: si el agente declara sistemáticamente menos (o más) que las tarifas públicas, todos los totales heredan ese sesgo sin avisar. La persona no sabe si sus cifras son las tarifas de LiteLLM o la palabra del agente, ni en qué modelos discrepan.

## Propuesta

En Precios, un bloque «Declarado frente a calculado» que, para los modelos con ambos datos en el periodo, suma el coste declarado por el agente y el coste que daría el catálogo con los mismos tokens, y muestra la diferencia en importe y porcentaje. Si la diferencia supera un margen visible (por ejemplo el 10 % con un mínimo de llamadas), se marca como aviso informativo en «Lo que deberías saber» y en `get_insights`, enlazando a este bloque. La app no cambia qué coste usa en los totales —eso seguiría siendo decisión visible en el origen de cada precio—, solo destapa la discrepancia para que la persona sepa con qué varas se está midiendo su mes.

## Cómo se vería

```text
┌ Precios · declarado frente a calculado (30d) ────┐
│  Modelo       Declarado  Calculado  Diferencia   │
│  gpt-codex      $8,10      $9,30    −13 % ⚠      │
│  sonnet-5      $18,40     $18,10    +2 %         │
│  haiku          $1,02      $1,02     0 %         │
│  Los totales usan el origen indicado en Precios. │
│  ⚠ = más del 10 % con 50+ llamadas               │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La procedencia de los precios ya es un valor del producto —cada modelo dice si viene de LiteLLM, de un snapshot, del agente o si falta—, y el catálogo ya recalcula costes con los mismos tokens. Contrastar ambas varas es un paso de transparencia sobre el cálculo que sostiene presupuestos y avisos, sin red nueva ni cambios en cómo se cobra nada. Añade confianza donde hoy hay una etiqueta que nadie verifica.

## Coste aproximado

M

## Riesgos

- No todos los agentes declaran coste, ni con el mismo criterio de caché; donde no haya par declarado/calculado suficiente, el bloque debe callar y no rellenar con estimaciones.
- Una diferencia grande puede ser legítima (planes con descuento o tarifas negociadas); el aviso debe decir «difieren», nunca «está mal», y no debe entrar en los presupuestos como error.
- Mostrar ambos costes puede tentar a promediarlos; los totales deben seguir usando una sola vara, nombrada en el propio bloque.
