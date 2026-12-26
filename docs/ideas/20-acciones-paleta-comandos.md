# Idea 20: acciones rápidas en la paleta Ctrl K

## Problema

El buscador con Ctrl K o Cmd K salta a un apartado, un proyecto o una sesión reciente, pero no hace nada: para actualizar precios, copiar el resumen, cambiar el periodo o abrir el presupuesto de un proyecto hay que navegar con el ratón hasta donde vive cada botón. Quien ya trabaja con el teclado abre la paleta, no encuentra la acción y vuelve al ratón, con lo que el atajo estrella de la app se queda en un índice de pantallas.

## Propuesta

Ampliar la paleta con acciones, mezcladas con los destinos y marcadas con un icono distinto: «Actualizar precios», «Copiar resumen en Markdown», «Reconstruir caché», «Ir al presupuesto de este proyecto», «Cambiar a periodo: hoy / 7 / 30 días» sobre el contexto actual, y «Abrir la sesión más cara de hoy». Las acciones respetan el filtro activo y piden confirmación dentro de la propia paleta cuando son destructivas (reconstruir), sin abrir diálogos encima que roben el foco. Lo reciente —últimas acciones y sesiones— sale primero al abrir sin texto. No se añaden atajos nuevos obligatorios: Ctrl K sigue siendo la única puerta, y todo lo que ofrece también existe con ratón donde ya está.

## Cómo se vería

```text
┌ Ctrl K ────────────────────────────────────────┐
│  > act…                                        │
│  ⚡ Actualizar precios                         │
│  ⚡ Copiar resumen en Markdown (30d, filtros)  │
│  → Apartado: By Activity                       │
│  → Proyecto: AgentBoard                        │
│  ⚡ Periodo: hoy   (sobre los filtros actuales)│
│  Enter ejecuta · Esc cierra y devuelve el foco │
└────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La paleta ya es la vía rápida de la app, con su foco atrapado y devuelto al cerrar; darle acciones convierte ese gesto aprendido en el mando único que ya parece ser. Cada acción propuesta ya existe en algún botón (precios, resumen, caché, presupuestos), así que es reunirlas bajo el filtro común, no inventar funciones nuevas ni un segundo sistema de atajos. Y mantiene la regla de escritorio: todo ocurre en la ventana, sin red nueva salvo la que ya hace «Actualizar precios».

## Coste aproximado

S

## Riesgos

- Una acción destructiva a dos teclas asusta: «Reconstruir caché» debe exigir una segunda pulsación de confirmación en la paleta y explicar que se pierde lo conservado, igual que su diálogo actual.
- Si la lista mezcla destinos y acciones sin distinguirlos, la persona abrirá pantallas queriendo ejecutar; el icono y el verbo («Actualizar…» frente a «Ir a…») deben separarlas siempre.
- Las acciones dependen del contexto (sin proyecto elegido no hay «su presupuesto»); lo que no aplique no se ofrece, en vez de ofrecerse desactivado sin explicar por qué.
