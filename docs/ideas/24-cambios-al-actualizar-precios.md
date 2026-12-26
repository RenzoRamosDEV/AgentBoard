# Idea 24: qué cambió al actualizar los precios

## Problema

Al pulsar «Actualizar precios», un catálogo nuevo recalcula los costes al momento. Eso es bueno, pero silencioso: el total del mes puede moverse unos dólares de golpe y nadie sabe si fue porque subió un modelo, porque otro por fin tiene precio o porque apareció una tarifa nueva. La persona solo ve que ayer su mes costaba una cosa y hoy otra, y no puede distinguir un cambio de tarifa de un cambio en su propio uso.

## Propuesta

Cuando un catálogo nuevo sustituya al anterior, Precios muestra un resumen del cambio antes de darlo por bueno en pantalla: modelos que suben o bajan (tarifa anterior y nueva), modelos que ganan precio y modelos que lo pierden, y el efecto neto estimado sobre el periodo activo («con las tarifas nuevas, tus últimos 30 días costarían $1,20 más»). El resumen queda guardado como «último cambio de precios» con su fecha, consultable hasta la siguiente actualización, y si el recalculo mueve un presupuesto de estado, se nombra también. No se guarda un histórico infinito: solo el último cambio, que es el que explica la cifra que se está viendo.

## Cómo se vería

```text
┌ Precios · cambio del 18 dic ─────────────────────┐
│  Efecto en tus últimos 30 días: +$1,20           │
│  ▲ sonnet-5  entrada $3,00 → $3,20               │
│  ● gpt-nuevo  sin precio → ya tiene precio       │
│  ▼ haiku       salida $5,00 → $4,80              │
│  Presupuestos: el mensual pasa a 81 % (aviso 80) │
│  [Entendido]  (queda en Precios hasta el próximo)│
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Los precios ya son de solo lectura desde el catálogo de LiteLLM, con origen por modelo y estado en vivo, en caché o integrado, y ya se sabe que un catálogo nuevo recalcula al momento. Este resumen solo hace visible ese momento que hoy es invisible, reutilizando el antes y el después que el propio recalculo conoce. No añade descargas ni cambia tarifas: explica por qué se movió tu dinero, con la misma red ya existente.

## Coste aproximado

S

## Riesgos

- El «efecto en 30 días» depende del filtro y del uso; debe calcularse sobre un alcance fijo y nombrado (por ejemplo el periodo activo) para no comparar peras con manzanas entre visitas.
- Guardar el último cambio obliga a conservar también las tarifas anteriores de los modelos afectados hasta enseñarlo; si la app se cierra antes, el resumen debe sobrevivir o perderse avisándolo, no mostrarse a medias.
- Un modelo que «gana precio» convierte un total parcial en completo; el resumen debe decirlo así para no atribuir la subida entera a tarifas.
