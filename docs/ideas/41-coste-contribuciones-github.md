# Idea 41: coste en IA junto a contribuciones de GitHub

## Problema

Con la cuenta conectada, el Resumen muestra el calendario de contribuciones de GitHub por un lado y el gasto en agentes por otro, sin cruzarlos. No se ve si los días de más contribuciones son también los de más gasto en IA, ni cuánto cuesta de media un día que acaba en contribuciones frente a uno que no. Las dos series diarias ya están en la app, separadas por unos centímetros de pantalla y sin ninguna lectura conjunta.

## Propuesta

En la tarjeta de GitHub del Resumen, un modo «Ver con gasto en IA» que superpone ambas series por día: bajo cada semana del calendario, el gasto en IA de ese día, y un resumen del periodo visible —«en días con contribuciones gastas de media $3,10 en IA; sin contribuciones, $0,80», con el número de días de cada grupo—. La superposición respeta que el calendario es del último año y el gasto depende de los logs locales, y cuando no hay cuenta conectada no aparece. No se pide ninguna petición nueva a GitHub: se reusa el calendario ya cacheado en `github-cache.json` y la serie diaria local, y cualquier «coste por contribución» se presenta como media descriptiva, nunca como precio por commit.

## Cómo se vería

```text
┌ GitHub · último año  [Ver con gasto en IA: sí] ──┐
│  ▓░▓▓░  calendario de contribuciones (como hoy)  │
│  $: 4,1 · 0,3 · 6,0 · — gasto IA bajo cada día   │
│                                                  │
│  Días con contribuciones (41): $3,10/día en IA   │
│  Días sin contribuciones (60): $0,80/día en IA   │
│  (medias del periodo visible, no precio/commit)  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El perfil de GitHub con su calendario y rachas y la serie diaria de gasto ya viven en el Resumen con la misma escala de días; cruzarlos es la lectura que la persona ya intenta hacer con la vista. No añade llamadas a la API de GitHub ni cambia qué commits cuentan como propios en el apartado Git —esto es calendario de contribuciones, no coste por commit—, y sin red se sigue usando la última copia cacheada, como hoy. Todo el cruce se calcula en local.

## Coste aproximado

S

## Riesgos

- Correlación no es causa: gastar más los días que se contribuye no dice que la IA «produzca» contribuciones, y el texto debe quedarse en medias por grupo sin flechas de mérito.
- El calendario de GitHub usa su propio huso y cierre de día; si difiere del local, un día puede desplazarse y debe aceptarse como aproximación visible, no alinearse en silencio.
- Sin cuenta o con la caché caducada, la tarjeta debe seguir valiendo por sí sola: la superposición es un extra que se oculta, no un requisito nuevo para ver el gasto.
