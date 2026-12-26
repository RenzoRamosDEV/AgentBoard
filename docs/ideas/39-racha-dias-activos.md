# Idea 39: racha y días activos usando agentes

## Problema

Con la cuenta de GitHub se ven las rachas de contribuciones, pero la constancia con los agentes —que es lo que esta app mide— no tiene resumen: no se sabe en cuántos días de los últimos 30 se usó algún agente, cuál es la racha actual de días con actividad ni si el uso se concentra en dos días intensos o se reparte. Daily Activity lo muestra día a día, sin destilar el hábito, y quien quiere repartir el gasto en vez de quemarlo en atracones no tiene esa lectura.

## Propuesta

En el Resumen, una tarjeta pequeña «Tu ritmo con agentes»: días activos del periodo (con al menos una sesión), racha actual de días seguidos con actividad, día medio cuando hay actividad (coste solo sobre días activos, no sobre todo el calendario) y el día de más gasto con su fecha. Todo calculado de la serie diaria ya guardada, sin cuenta de GitHub y sin gamificación: sin medallas, sin avisos y sin comparación con nadie. Al pulsarla se abre Daily Activity en el mismo periodo. La racha se rompe por días sin sesiones, no por días sin abrir la app, y un día con solo modelos locales gratuitos también cuenta como activo, diciendo su coste en tokens si hace falta.

## Cómo se vería

```text
┌ Tu ritmo con agentes ──────── últimos 30 días ───┐
│  Días activo: 18 de 30 · Racha actual: 4 días    │
│  Día con actividad (media): $3,40                │
│  Tu día más intenso: 12 dic · $11,20             │
│  ●●●○●●○ … (mini serie de días activo/inactivo)  │
│  Sin GitHub: sale de tus logs locales            │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La app ya calcula la serie diaria completa y ya distingue días con y sin actividad para sus picos y medias; este resumen solo destila constancia en vez de importe. Es distinto de las rachas de GitHub —que miden contribuciones y piden cuenta— porque mide uso de agentes en local y funciona para todo el mundo. Ayuda a repartir el trabajo con agentes a lo largo del mes, que es otra forma de cuidar el presupuesto sin poner un solo límite nuevo.

## Coste aproximado

S

## Riesgos

- Una racha puede incentivar gastar por no romperla; el texto debe quedarse en descriptivo («esto pasó»), sin felicitaciones ni avisos de «racha en peligro».
- Con «conservar el historial» desactivado y logs rotados, los días viejos pueden desaparecer y acortar rachas pasadas; la tarjeta mide lo que hay en datos, como todo el panel.
- El «día medio con actividad» no debe mezclarse con la media diaria del periodo que usa la proyección; son dos cifras con nombres que deben distinguirse en la ayuda.
