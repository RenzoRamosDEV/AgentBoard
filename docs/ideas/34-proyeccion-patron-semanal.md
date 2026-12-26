# Idea 34: proyección del mes con patrón semanal

## Problema

La proyección a fin de mes extrapola el gasto acumulado como si todos los días fueran iguales. Para quien solo programa entre semana, eso infla o desinfla la cifra según cuándo se mire: un lunes por la mañana «parece» que el mes será barato y un viernes, carísimo. La persona no sabe si creerse la proyección frente a su presupuesto, porque el cálculo ignora el patrón que su propio uso ya muestra.

## Propuesta

Mejorar la proyección usando el patrón semanal del propio historial: el gasto medio de cada día de la semana en las últimas 8 semanas pondera los días que quedan del mes, en vez de repartir una media única. La cifra se acompaña de una banda sencilla —«entre $48 y $59 según se parezcan las semanas que quedan a las últimas»— calculada de la dispersión de esas semanas, sin prometer más precisión de la que hay. Donde hoy está la proyección, se añade «cómo se calcula» en una línea: media simple o patrón semanal, y con menos de tres semanas de historial se usa la media simple y se dice por qué. El aviso de presupuesto al 80 % y al 100 % sigue funcionando sobre la proyección central.

## Cómo se vería

```text
┌ Resumen ─────────────────────────────────────────┐
│  Mes: $38,10                                     │
│  Proyección: $53  (banda $48–$59)                │
│   Patrón semanal: lun–vie alto, fin de semana 0  │
│   Presupuesto $60: dentro, incluso en banda alta │
│  [¿Cómo se calcula?] últimas 8 semanas por día   │
│                                                  │
│  Gráfico: días restantes en sombreado con banda  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La proyección y su aviso contra presupuesto ya son centrales («gasto acumulado extrapolado a fin de mes»), y la serie diaria por fechas ya existe para calcularla mejor. Cambiar solo el estimador —con su banda y su explicación— hace creíble una cifra que hoy se mira con sospecha, sin añadir datos externos ni calendarios laborales de ningún país: el patrón sale de los propios logs. Todo sigue calculándose en local tras cada relectura.

## Coste aproximado

M

## Riesgos

- Un cambio reciente de hábito (empezar a trabajar fines de semana) hará que el patrón mienta unas semanas; la banda debe ensancharse cuando las últimas semanas no se parecen entre sí.
- Festivos y vacaciones no se conocen y no deben inventarse: la explicación ha de limitarse a «días de la semana», sin prometer calendario laboral.
- Si la banda y la cifra simple conviven sin jerarquía visual, nadie sabrá cuál manda para el presupuesto; el aviso debe anclarse a la central y decirlo.
