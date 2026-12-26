# Idea 02: comparar dos periodos elegidos a mano

## Problema

Hoy «Comparar con el periodo anterior» contrasta el periodo activo con el inmediatamente anterior y del mismo tamaño. Eso no responde preguntas muy comunes: «¿gasté más en el sprint pasado que en este?», «¿qué cambió entre noviembre y diciembre?» o «¿salió más barato el proyecto antes y después de cambiar de modelo por defecto?». Esos dos tramos rara vez son «el periodo anterior» de un preset de 7, 30 o 90 días.

## Propuesta

Añadir un modo «Comparar periodos» con dos selectores de fechas, A y B, cada uno con inicio y fin elegibles en un calendario o con atajos (esta semana, semana pasada, este mes, mes pasado). Al activarlo, el Resumen y los apartados By Agent, By Project y By Model muestran A frente a B: coste, sesiones, llamadas y cache hit de cada periodo y la diferencia en importe y en porcentaje. El filtro de agentes y proyectos sigue aplicando a ambos lados a la vez, para que la comparación sea del mismo alcance. Si un tramo no tiene datos, se dice «sin datos» en vez de mostrar un cero que parezca un ahorro.

## Cómo se vería

```text
┌ Comparar periodos ───────────────────────────────────┐
│  A: [01 dic ▾] – [15 dic ▾]   B: [16 dic ▾] – [31 dic ▾] │
│                                                        │
│               A        B       Diferencia              │
│  Coste      $42,10   $31,80    −$10,30  (−24 %)        │
│  Sesiones      61       48      −13                    │
│  Caché hit    78 %     84 %     +6 puntos              │
│                                                        │
│  Por modelo: sonnet-5 baja, opus sube… (tabla A/B)     │
└────────────────────────────────────────────────────────┘
```

## Por qué encaja en AgentBoard

La comparación ya es parte del producto —variación en los KPIs y línea discontinua del periodo anterior—, pero atada a un tramo automático. Dejar elegir los dos tramos convierte esa misma maquinaria en una herramienta de decisión (antes/después de un cambio de modelo, de equipo o de hábito) sin salir de la app ni exportar nada. Todo se calcula con las consultas agregadas existentes cambiando solo el rango de fechas, en local y sin red.

## Coste aproximado

M

## Riesgos

- Comparar tramos de distinta duración sin normalizar engaña: conviene mostrar también el coste por día de cada lado.
- Dos rangos que se solapan deben avisarse, porque la «diferencia» dejaría de contar dos veces los mismos días sin que se note.
- La interfaz de dos calendarios puede complicar la barra superior; mejor un panel propio que se abre solo en este modo y deja los presets como están.
