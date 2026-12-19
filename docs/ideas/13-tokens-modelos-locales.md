# Idea 13: vigilar tokens en modelos locales gratuitos

## Problema

Los modelos locales (Ollama, LM Studio, GGUF) cuestan 0 en el catálogo, y eso es correcto en dinero, pero en By Model quedan como si no se usaran: coste cero, sin señal de cuánto contexto queman, cuánto tardan ni si están desplazando trabajo que antes iba a un modelo de pago. Quien corre en local para ahorrar no puede comprobar el ahorro ni detectar un bucle que genera millones de tokens gratis pero lentos.

## Propuesta

Cuando un modelo sea local gratuito, By Model y el Resumen lo miden en tokens en vez de en dinero: tokens de entrada, de salida y de caché por día, con su evolución, y un «tope de tokens» opcional por día con aviso al 80 % y al 100 % reutilizando las notificaciones de presupuesto pero expresadas en tokens (por ejemplo, «hoy llevas 38 M de 50 M de tokens locales»). Además, una línea informativa estima el coste evitado con el modelo de pago más barato del catálogo, etiquetada como estimación, para responder «¿cuánto me ahorra correr en local?» sin asignar un precio falso al modelo local.

## Cómo se vería

```text
┌ By Model ───────────────── periodo: 30d ─────────┐
│  llama-local (local)  42 M tok   salida 9 M      │
│   Hoy: 6,1 M / tope 10 M  ██████░░  61 %        │
│   Coste evitado (est.): ~$7,30 con el más barato │
│  claude-sonnet-5      $18,40  842 llamadas  …    │
│  (los de pago, en dinero como hoy)               │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La app ya distingue el origen «local gratis» en precios y ya guarda los tokens de cada llamada, así que no hace falta inventar un precio manual para estos modelos: se cambia la unidad donde el dinero es siempre cero. El tope en tokens hereda la maquinaria de presupuestos y avisos tras cada relectura, todo en local y sin red. Complementa a los presupuestos en dólares sin mezclarlos: cada modelo se vigila en la unidad que le dice algo a la persona usuaria.

## Coste aproximado

M

## Riesgos

- El «coste evitado» depende del modelo de referencia elegido; debe nombrar ese modelo junto a la cifra y marcarse estimación, o parecerá un ahorro exacto.
- Un tope en tokens no debe disparar los avisos en dólares ni compartir su deduplicación, o se mezclarán umbrales distintos en el mismo mes.
- Si el agente local no anota la caché igual que los de pago, el desglose debe mostrar solo lo registrado, sin rellenar huecos.
