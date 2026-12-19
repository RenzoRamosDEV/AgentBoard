# Idea 29: ritmo diario seguro para el presupuesto

## Problema

La proyección dice si el mes acabará por encima del presupuesto, pero no dice qué hacer hoy. A mitad de mes la persona sabe que lleva $38 de $60, y no si puede gastar $3 hoy con tranquilidad o si debería bajar a $1: tiene que dividir a mano lo que queda entre los días que quedan y compararlo con su ritmo, que está en otro sitio. El aviso llega al 80 %, cuando a veces ya es tarde para corregir suave.

## Propuesta

En el Resumen, junto al presupuesto mensual, una línea de ritmo: «Te quedan $22 para 11 días: unos $2,00 por día. Hoy llevas $1,10». Si el gasto de hoy supera ese ritmo seguro, se tiñe como aviso suave, sin notificación. Lo mismo, en pequeño, para presupuestos por proyecto o por agente en Precios y presupuestos. Los días con la app sin datos no cuentan como días de gasto cero a favor: el cálculo usa días naturales que quedan, lo dice en una nota, y si no hay presupuesto mensual fijado, la línea no aparece. Es una división honesta sobre el gasto ya calculado, sin predicciones nuevas: la proyección actual sigue existiendo al lado, contando otra cosa.

## Cómo se vería

```text
┌ Resumen ─────────────────────────────────────────┐
│  Presupuesto del mes  $38,10 / $60  ██████░░ 64 %│
│  Ritmo seguro: $2,00/día (quedan $21,90 · 11 días)│
│   Hoy: $1,10 ✓ dentro del ritmo                  │
│   Proyección a fin de mes: $57,40 (como hoy)     │
│                                                  │
│  Precios › proyecto AgentBoard: ritmo $0,80/día  │
└──────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

«Ver el coste del día y del mes, la proyección a fin de mes y un aviso al acercarse al presupuesto» ya es un uso declarado en el README, y los presupuestos con su proyección ya existen. El ritmo seguro solo convierte ese aviso tardío en una cifra diaria accionable con la misma información, recalculada tras cada relectura y en local. No fija límites nuevos ni manda notificaciones: ayuda a llegar al 80 % más tarde o a no llegar.

## Coste aproximado

S

## Riesgos

- Gastar en días no laborables es lo normal para mucha gente; el ritmo por día natural debe presentarse como media orientativa, nunca como «límite de hoy», o castigará fines de semana de trabajo.
- Con «conservar el historial» o totales parciales por modelos sin precio, lo que «queda» puede estar infravalorado; la línea debe heredar el aviso de parcialidad si lo hay.
- Si quedan un solo día, la cifra se vuelve trivialmente el resto entero; conviene mostrarla igual pero sin lenguaje de ritmo, que ya no aplica.
