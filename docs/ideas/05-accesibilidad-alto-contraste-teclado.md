# Idea 05: alto contraste y uso completo con teclado

## Problema

La app ya cuida detalles sueltos —contraste del texto tenue, foco en la paleta de comandos, filtrar el gráfico con teclado—, pero no hay una forma de usarla entera sin ratón ni de asegurar la lectura con baja visión: gráficos que solo se entienden por color, focos poco visibles al tabular y tablas sin descripción para lector de pantalla dejan fuera a parte de las personas usuarias en justo la información que vienen a buscar: cuánto gastan.

## Propuesta

Un apartado «Accesibilidad» en Ajustes con tres compromisos concretos. Primero, un tema de alto contraste (tercer tema junto a «Gris piedra» y «Oscuro») con contraste AAA en texto y bordes visibles en tablas y gráficos, sin depender solo del color: cada serie del gráfico lleva además patrón o etiqueta directa. Segundo, navegación completa con teclado en todos los apartados: orden de tabulación lógico, foco siempre visible, atajos para cambiar de apartado y una ventana de ayuda con `?` que lista los atajos, incluido Ctrl K. Tercero, respeto a las preferencias del sistema desde el primer arranque: movimiento reducido y contraste aumentado del sistema operativo se detectan y se aplican sin tener que buscar el ajuste. Las tablas ofrecen además un resumen en texto («tabla con alternativa textual») que el lector de pantalla puede leer: totales y las tres filas mayores dichas en una frase.

## Cómo se vería

```text
┌ Ajustes › Accesibilidad ──────────────────────┐
│  Tema   ( ) Gris piedra ( ) Oscuro (•) Contraste│
│  [x] Respetar movimiento reducido del sistema  │
│  [x] Resumen en texto de tablas y gráficos     │
│  Atajos:  ? ayuda · Ctrl K buscar · g luego r  │
│           Resumen · Tab moverse · Enter abrir  │
│                                                │
│  By Model en texto: «sonnet-5, $18,40, 842     │
│  llamadas; gpt-5-codex, $9,10…»               │
└────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

El panel lateral, la barra de filtros, Ctrl K y los dos temas ya existen; esto los hace utilizables por quien navega con teclado o lector de pantalla sin cambiar qué muestra la app. Es coherente con el cuidado ya puesto en contraste y foco, lo ordena en un sitio encontrable —Ajustes, con sus pestañas actuales— y no pide red ni dependencias nuevas de pago. No es un «tema claro»: es contraste, foco y texto alternativo sobre los temas actuales, pensado para leer cifras, no para redecorar.

## Coste aproximado

L

## Riesgos

- Un tercer tema obliga a mantener tokens de color por triplicado; conviene derivarlo de variables de contraste sobre los temas actuales en vez de copiar estilos pantalla a pantalla.
- Los resúmenes en texto deben generarse de los mismos datos que la tabla, o dirán otra cosa cuando cambien los filtros.
- Los atajos con letras pueden chocar con la escritura en buscadores; deben desactivarse mientras un campo de texto tiene el foco, como ya hace la paleta.
