# Idea 07: presupuesto mensual por modelo

## Problema

Hay presupuestos mensual, diario y por proyecto o agente, pero no por modelo. Quien quiere contener justo el gasto que más duele —«que el modelo caro no pase de 20 $ este mes»— no tiene forma de vigilarlo: By Model muestra cuánto lleva cada modelo, pero sin límite ni aviso, así que el exceso se descubre al cerrar el mes en el total, mezclado con el modelo barato que sí se quería usar sin freno.

## Propuesta

Permitir fijar un presupuesto mensual por modelo en Precios y presupuestos, junto a los actuales por proyecto o agente: elegir un modelo de la lista de precios, poner un límite en USD y ver su barra de progreso con el gasto del mes y su proyección, igual que los demás presupuestos. Al llegar al 80 % y al 100 % se avisa con la notificación nativa existente, una vez por umbral y mes, reutilizando las preferencias de avisos (activar 80 %, 100 % o ninguno). El modelo sin precio no puede tener presupuesto, y se explica en el desplegable. Borrar el presupuesto es un clic y no toca ningún otro límite.

## Cómo se vería

```text
┌ Precios y presupuestos › Presupuestos ───────────┐
│  Mensual total        $62 / $80  ██████░░  78 %  │
│  Por proyecto…        (como hoy)                 │
│  Por agente…          (como hoy)                 │
│  Por modelo (nuevo)                              │
│   claude-opus-*   $16,20 / $20  ████████░  81 %  │
│                   proyección $24 → aviso 80 % ✓  │
│   [+ Añadir modelo]  (elige de By Model)         │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

Completa la familia de presupuestos que la app ya anuncia —«avisos al 80 % y al 100 %»— con la única dimensión que falta y que By Model ya mide. Reutiliza la maquinaria probada de límites, proyección a fin de mes y notificaciones tras cada relectura, con el mismo formato de chequeo; no necesita red ni cambia el cálculo de costes, solo agrega el gasto por una clave que ya se guarda. Es distinto de vigilar agentes o proyectos: el mismo agente puede mezclar modelos, y es el modelo lo que se quiere frenar.

## Coste aproximado

S

## Riesgos

- Los nombres de modelo varían por versión (fechas y sufijos); hay que decidir si el límite es por modelo exacto o por familia, y decirlo al elegirlo para no prometer un freno que no cubre la versión nueva.
- Un catálogo que por fin da precio a un modelo sin precio cambia su gasto de golpe; la barra debe apoyarse en el coste recalculado, como hoy al actualizar precios.
- Demasiados avisos cansan: deben compartir la deduplicación por umbral y mes de los presupuestos actuales, no crear una segunda lista.
